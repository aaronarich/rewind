//! Looks up an uploaded Apple Music library on Spotify, then saves what was found.

use std::collections::HashSet;
use std::time::Duration;

use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use laravel::task;

use crate::actions::sync_spotify::{SyncFailure, refresh_token_if_expiring};
use crate::config::services::Spotify;
use crate::models::{LibrarySnapshot, SnapshotItem, SnapshotPlaylist, SpotifyConnection};
use crate::services::cover_art::{closest_match, comparable};
use crate::services::spotify::{self, SpotifyError, SpotifyTrack};
use crate::services::spotify_library as library;

/// Lookups per job run, so a large library is worked through in pieces that each finish in good time.
const LOOKUPS_PER_RUN: u64 = 200;
/// The longest rate limit worth waiting out inside the job. Longer ones put it back on the queue.
const MAX_SHORT_WAIT: Duration = Duration::from_secs(60);
const MAX_RATE_LIMIT_RETRIES: usize = 3;
const PLAYLIST_CHUNK: u64 = 100;
const MAX_QUERY_CHARS: usize = 250;
const MAX_PLAYLIST_NAME_CHARS: usize = 100;
const MAX_DESCRIPTION_CHARS: usize = 300;
const SONG_KINDS: [&str; 2] = [SnapshotItem::SAVED_TRACK, SnapshotItem::PLAYLIST_TRACK];

/// What the job should do next.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    Finished,
    /// Run again after this long: there is more to do, or Spotify asked for a pause.
    Again(Duration),
}

enum Stop {
    /// The user discarded the upload while it was being worked on.
    Discarded,
    RateLimited(Duration),
    Spotify(SpotifyError),
    Internal(laravel::Error),
}

impl From<laravel::Error> for Stop {
    fn from(error: laravel::Error) -> Self {
        Self::Internal(error)
    }
}

impl From<SyncFailure> for Stop {
    fn from(failure: SyncFailure) -> Self {
        match failure {
            SyncFailure::Spotify(error) => Self::Spotify(error),
            SyncFailure::Internal(error) => Self::Internal(error),
        }
    }
}

/// Makes one Spotify request. A macro, because a job's future cannot carry an async closure.
macro_rules! request {
    ($session:expr, $token:ident => $call:expr) => {{
        let mut retries = 0;
        loop {
            let $token = $session.prepare().await?;
            match $call.await {
                Ok(value) => break Ok::<_, Stop>(value),
                Err(error) => {
                    if let Err(stop) = $session.back_off(error, &mut retries).await {
                        break Err(stop);
                    }
                }
            }
        }
    }};
}

/// Carries on with whichever phase the upload is in. Safe to run again after any interruption.
pub async fn transfer_to_spotify(snapshot: &mut LibrarySnapshot, config: &Spotify) -> laravel::Result<Step> {
    let phase = snapshot.transfer_status.clone();
    let done = match phase.as_deref() {
        Some(LibrarySnapshot::MATCHING) => LibrarySnapshot::MATCHED,
        Some(LibrarySnapshot::ADDING) => LibrarySnapshot::ADDED,
        _ => return Ok(Step::Finished),
    };

    let Some(connection) = SpotifyConnection::first_where(SpotifyConnection::user_id.eq(snapshot.user_id)).await?
    else {
        fail(snapshot, "No Spotify account is connected.").await?;
        return Ok(Step::Finished);
    };
    if snapshot.transfer_note.is_some() || snapshot.transfer_resumes_at.is_some() {
        update!(snapshot {
            transfer_note: None::<String>,
            transfer_resumes_at: None,
        })
        .await?;
    }

    let mut session = Session {
        connection,
        config,
        snapshot_id: snapshot.id,
    };
    let result = if done == LibrarySnapshot::MATCHED {
        session.match_items(snapshot).await
    } else {
        session.add_items(snapshot).await
    };

    match result {
        Ok(Step::Finished) => {
            update!(snapshot {
                transfer_status: Some(done.to_owned()),
            })
            .await?;
            Ok(Step::Finished)
        }
        Ok(step) => Ok(step),
        Err(Stop::Discarded) => Ok(Step::Finished),
        Err(Stop::RateLimited(wait)) => {
            update!(snapshot {
                transfer_note: Some("Spotify asked Rewind to slow down.".to_owned()),
                transfer_resumes_at: Some(laravel::now().timestamp().plus((wait.as_secs() as i64).seconds())),
            })
            .await?;
            Ok(Step::Again(wait))
        }
        // Trying again can't fix these: the user has to reconnect.
        Err(Stop::Spotify(
            error @ (SpotifyError::AuthRevoked
            | SpotifyError::Unauthorized
            | SpotifyError::InsufficientScope
            | SpotifyError::Configuration(_)),
        )) => {
            tracing::warn!(snapshot_id = snapshot.id, error = %error, "Spotify refused a library upload");
            fail(
                snapshot,
                "Spotify needs to be reconnected. Reconnect it in Settings, then carry on.",
            )
            .await?;
            Ok(Step::Finished)
        }
        Err(Stop::Spotify(error)) => Err(error.into()),
        Err(Stop::Internal(error)) => Err(error),
    }
}

pub async fn fail(snapshot: &mut LibrarySnapshot, message: &str) -> laravel::Result<()> {
    update!(snapshot {
        transfer_status: Some(LibrarySnapshot::FAILED.to_owned()),
        transfer_note: Some(message.to_owned()),
        transfer_resumes_at: None,
    })
    .await?;

    Ok(())
}

/// Marks the upload as worked on, so the page can tell it from one whose worker has gone.
async fn touch(snapshot: &mut LibrarySnapshot) -> laravel::Result<()> {
    update!(snapshot {
        updated_at: laravel::now().timestamp(),
    })
    .await?;

    Ok(())
}

struct Session<'a> {
    connection: SpotifyConnection,
    config: &'a Spotify,
    snapshot_id: i64,
}

impl Session<'_> {
    /// Waits this request's turn and returns a token that will last it.
    async fn prepare(&mut self) -> Result<String, Stop> {
        if LibrarySnapshot::find(self.snapshot_id).await?.is_none() {
            return Err(Stop::Discarded);
        }
        refresh_token_if_expiring(&mut self.connection, self.config).await?;
        task::sleep(self.config.transfer_interval_ms.milliseconds()).await;

        Ok(self.connection.access_token.to_string())
    }

    /// Waits out a short rate limit so the request can be made again, and gives up on anything else.
    async fn back_off(&self, error: SpotifyError, retries: &mut usize) -> Result<(), Stop> {
        let SpotifyError::RateLimited { retry_after } = error else {
            return Err(Stop::Spotify(error));
        };
        let wait = retry_after.unwrap_or(MAX_SHORT_WAIT);
        if wait > MAX_SHORT_WAIT || *retries >= MAX_RATE_LIMIT_RETRIES {
            return Err(Stop::RateLimited(wait));
        }
        *retries += 1;
        task::sleep((wait.as_secs() as i64).seconds()).await;

        Ok(())
    }

    async fn match_items(&mut self, snapshot: &mut LibrarySnapshot) -> Result<Step, Stop> {
        let pending = SnapshotItem::query()
            .filter(SnapshotItem::library_snapshot_id.eq(snapshot.id) & SnapshotItem::match_id.is_null())
            .order_by(SnapshotItem::id.asc())
            .limit(LOOKUPS_PER_RUN)
            .get()
            .await?;

        // The same song is often liked and in several playlists, and only needs looking up once.
        let mut looked_up = HashSet::new();
        for item in pending {
            let song = SONG_KINDS.contains(&item.kind.as_str());
            if song
                && !looked_up.insert((
                    item.isrc.clone(),
                    item.isrc
                        .is_none()
                        .then(|| (item.name.clone(), item.artist_name.clone())),
                ))
            {
                continue;
            }

            let found = self.find(&item).await?.unwrap_or_default();

            let unmatched = SnapshotItem::query()
                .filter(SnapshotItem::library_snapshot_id.eq(snapshot.id) & SnapshotItem::match_id.is_null());
            let same = if !song {
                unmatched.filter(SnapshotItem::id.eq(item.id))
            } else if let Some(isrc) = &item.isrc {
                unmatched.filter(SnapshotItem::kind.is_in(SONG_KINDS) & SnapshotItem::isrc.eq(isrc.clone()))
            } else {
                unmatched.filter(
                    SnapshotItem::kind.is_in(SONG_KINDS)
                        & SnapshotItem::isrc.is_null()
                        & SnapshotItem::name.eq(item.name.clone())
                        & SnapshotItem::artist_name.eq(item.artist_name.clone()),
                )
            };
            same.update().match_id(Some(found)).await?;
        }

        let remaining = SnapshotItem::query()
            .filter(SnapshotItem::library_snapshot_id.eq(snapshot.id) & SnapshotItem::match_id.is_null())
            .count()
            .await?;

        touch(snapshot).await?;

        Ok(if remaining == 0 {
            Step::Finished
        } else {
            Step::Again(Duration::from_secs(1))
        })
    }

    async fn find(&mut self, item: &SnapshotItem) -> Result<Option<String>, Stop> {
        let artist = item.artist_name.as_deref().unwrap_or_default();
        let by_name: String = format!("{} {artist}", plain_title(&item.name))
            .chars()
            .take(MAX_QUERY_CHARS)
            .collect();

        match item.kind.as_str() {
            SnapshotItem::SAVED_ALBUM => {
                let albums = request!(self, token => spotify::search_albums(&token, &by_name))?;
                let found = closest_match(&albums, primary_artist(artist), &item.name)
                    .or_else(|| closest_match(&albums, artist, &item.name));

                Ok(found
                    .and_then(|album| album.id.as_ref())
                    .map(|id| format!("spotify:album:{id}")))
            }
            SnapshotItem::FOLLOWED_ARTIST => {
                let artists = request!(self, token => library::search_artists(&token, &item.name))?;

                Ok(artists
                    .iter()
                    .find(|found| comparable(&found.name) == comparable(&item.name))
                    .map(|found| format!("spotify:artist:{}", found.id)))
            }
            _ => self.find_track(item, &by_name).await,
        }
    }

    async fn find_track(&mut self, item: &SnapshotItem, by_name: &str) -> Result<Option<String>, Stop> {
        // The recording code is exact, so it needs no further checking.
        if let Some(isrc) = &item.isrc {
            let query = format!("isrc:{isrc}");
            let tracks = request!(self, token => spotify::search_tracks(&token, &query, 10))?;
            let album = item.album_name.as_deref().map(comparable);
            let same_album = tracks
                .iter()
                .find(|track| track.release_name().map(|name| comparable(&name)) == album);

            if let Some(uri) = same_album.or_else(|| tracks.first()).and_then(track_uri) {
                return Ok(Some(uri));
            }
        }

        let tracks = request!(self, token => spotify::search_tracks(&token, by_name, 10))?;
        let artist = item.artist_name.as_deref().unwrap_or_default();

        Ok(tracks
            .iter()
            .find(|track| same_song(track, &item.name, artist))
            .and_then(track_uri))
    }

    async fn add_items(&mut self, snapshot: &mut LibrarySnapshot) -> Result<Step, Stop> {
        for kind in [
            SnapshotItem::SAVED_TRACK,
            SnapshotItem::SAVED_ALBUM,
            SnapshotItem::FOLLOWED_ARTIST,
        ] {
            loop {
                let waiting = self
                    .waiting(SnapshotItem::kind.eq(kind))
                    .order_by(SnapshotItem::position.desc())
                    .limit(library::SAVE_LIMIT as u64)
                    .get()
                    .await?;
                if waiting.is_empty() {
                    break;
                }

                let mut seen = HashSet::new();
                let uris: Vec<String> = waiting
                    .into_iter()
                    .filter_map(|item| item.match_id)
                    .filter(|uri| seen.insert(uri.clone()))
                    .collect();
                request!(self, token => library::save(&token, &uris))?;

                self.waiting(SnapshotItem::kind.eq(kind) & SnapshotItem::match_id.is_in(uris))
                    .update()
                    .added(true)
                    .await?;
                touch(snapshot).await?;
            }
        }

        let playlists = SnapshotPlaylist::query()
            .filter(SnapshotPlaylist::library_snapshot_id.eq(snapshot.id))
            .order_by(SnapshotPlaylist::id.asc())
            .get()
            .await?;
        for playlist in playlists {
            self.add_playlist(playlist).await?;
            touch(snapshot).await?;
        }

        Ok(Step::Finished)
    }

    /// Matched items that are not on Spotify yet.
    fn waiting(&self, which: db::Condition) -> db::Builder<SnapshotItem> {
        SnapshotItem::query().filter(
            SnapshotItem::library_snapshot_id.eq(self.snapshot_id)
                & SnapshotItem::added.eq(false)
                & SnapshotItem::match_id.ne("")
                & which,
        )
    }

    async fn add_playlist(&mut self, mut playlist: SnapshotPlaylist) -> Result<(), Stop> {
        let mut recreated = false;

        loop {
            let waiting = self
                .waiting(SnapshotItem::snapshot_playlist_id.eq(playlist.id))
                .order_by(SnapshotItem::position.asc())
                .limit(PLAYLIST_CHUNK)
                .get()
                .await?;
            if waiting.is_empty() {
                return Ok(());
            }

            let target = match &playlist.target_id {
                Some(target) => target.clone(),
                None => {
                    let name: String = playlist.name.chars().take(MAX_PLAYLIST_NAME_CHARS).collect();
                    // Spotify rejects line breaks in a description.
                    let description: Option<String> = playlist.description.as_deref().map(|text| {
                        text.split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ")
                            .chars()
                            .take(MAX_DESCRIPTION_CHARS)
                            .collect()
                    });
                    let created = request!(
                        self,
                        token => spotify::create_playlist(&token, &name, description.as_deref(), false)
                    )?;
                    update!(playlist {
                        target_id: Some(created.id.clone()),
                    })
                    .await?;
                    created.id
                }
            };

            let uris: Vec<String> = waiting.iter().filter_map(|item| item.match_id.clone()).collect();
            let added = request!(self, token => spotify::add_tracks_to_playlist(&token, &target, &uris));

            match added {
                Ok(_) => {
                    let ids: Vec<i64> = waiting.iter().map(|item| item.id).collect();
                    SnapshotItem::query()
                        .filter(SnapshotItem::id.is_in(ids))
                        .update()
                        .added(true)
                        .await?;
                }
                // Deleted in Spotify since an earlier run: make it again, from the top.
                Err(Stop::Spotify(SpotifyError::ApiStatus(404))) if !recreated => {
                    recreated = true;
                    update!(playlist {
                        target_id: None::<String>
                    })
                    .await?;
                    SnapshotItem::query()
                        .filter(SnapshotItem::snapshot_playlist_id.eq(playlist.id))
                        .update()
                        .added(false)
                        .await?;
                }
                Err(stop) => return Err(stop),
            }
        }
    }
}

fn track_uri(track: &SpotifyTrack) -> Option<String> {
    track.id.as_ref().map(|id| format!("spotify:track:{id}"))
}

/// A wrong song is worse than a missing one, so title and artist must both agree.
fn same_song(track: &SpotifyTrack, title: &str, artist: &str) -> bool {
    let whole = comparable(artist);
    let first = comparable(primary_artist(artist));

    comparable(&plain_title(&track.name)) == comparable(&plain_title(title))
        && track.artists.iter().any(|found| {
            let found = comparable(&found.name);
            found == whole || found == first
        })
}

/// Apple credits collaborations in one string, such as "A, B & C".
fn primary_artist(artist: &str) -> &str {
    let end = [", ", " & "]
        .iter()
        .filter_map(|separator| artist.find(separator))
        .min()
        .unwrap_or(artist.len());

    &artist[..end]
}

/// Drops the labels the two services disagree on (remasters and guest artists), but keeps ones that
/// name a different recording, such as "(Live)".
fn plain_title(title: &str) -> String {
    let mut plain = String::with_capacity(title.len());
    let mut rest = title;

    while let Some(start) = rest.find(['(', '[']) {
        let Some(length) = rest[start..].find([')', ']']) else {
            break;
        };
        let end = start + length + 1;
        let label = rest[start + 1..end - 1].to_lowercase();
        let noise = label.contains("remaster") || label.starts_with("feat.") || label.starts_with("with ");

        plain.push_str(if noise { &rest[..start] } else { &rest[..end] });
        rest = &rest[end..];
    }
    plain.push_str(rest);

    let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    match plain.rsplit_once(" - ") {
        Some((name, suffix)) if suffix.to_lowercase().contains("remaster") => name.to_owned(),
        _ => plain,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remaster_and_guest_labels_are_dropped_but_live_versions_are_not() {
        assert_eq!(plain_title("Come Together - Remastered 2019"), "Come Together");
        assert_eq!(plain_title("Come Together (2019 Remaster)"), "Come Together");
        assert_eq!(plain_title("Stay (feat. Mikky Ekko)"), "Stay");
        assert_eq!(plain_title("Creep (Live)"), "Creep (Live)");
        assert_eq!(plain_title("Lover (with Someone) [Live]"), "Lover [Live]");
        assert_eq!(plain_title("Broken (bracket"), "Broken (bracket");
    }

    #[test]
    fn the_first_artist_of_a_collaboration_is_recognised() {
        assert_eq!(primary_artist("A, B & C"), "A");
        assert_eq!(primary_artist("Simon & Garfunkel"), "Simon");
        assert_eq!(primary_artist("Radiohead"), "Radiohead");
    }
}
