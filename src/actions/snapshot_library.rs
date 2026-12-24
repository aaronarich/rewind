use laravel::db;
use laravel::model::{create, row, update};
use laravel::prelude::*;
use laravel::task;
use serde_json::Value;

use crate::actions::sync_spotify::{SyncFailure, refresh_token_if_expiring};
use crate::config::services::Spotify;
use crate::models::{LibrarySnapshot, SnapshotItem, SnapshotPlaylist, SpotifyConnection};
use crate::services::spotify::SpotifyError;
use crate::services::spotify_library::{self as api, Page};

/// The longest rate limit worth waiting out inside the job. Longer ones fail the snapshot.
const MAX_RATE_LIMIT_WAIT_SECS: u64 = 60;
const MAX_RATE_LIMIT_RETRIES: usize = 3;
const INSERT_CHUNK: usize = 500;

struct Item {
    kind: &'static str,
    external_id: Option<String>,
    isrc: Option<String>,
    name: String,
    artist_name: Option<String>,
    album_name: Option<String>,
    added_at: Option<String>,
}

struct Playlist {
    external_id: String,
    name: String,
    description: Option<String>,
    readable: bool,
    reported_total: i64,
    tracks: Vec<Item>,
}

/// A list Spotify hands out a page at a time: most by offset, followed artists by cursor.
enum List<'a> {
    Offset(&'a str, usize),
    Artists(Option<&'a str>),
}

struct Library {
    items: Vec<Item>,
    playlists: Vec<Playlist>,
}

/// Copies the connected Spotify library into the snapshot. Nothing on Spotify is changed.
pub async fn snapshot_library(snapshot: &mut LibrarySnapshot, config: &Spotify) -> laravel::Result<()> {
    let Some(connection) = SpotifyConnection::first_where(SpotifyConnection::user_id.eq(snapshot.user_id)).await?
    else {
        return fail(snapshot, "No Spotify account is connected.").await;
    };

    let mut reader = Reader { connection, config };

    match reader.library().await {
        Ok(library) => store(snapshot, library).await,
        Err(SyncFailure::Spotify(error)) => fail(snapshot, &error.to_string()).await,
        Err(SyncFailure::Internal(error)) => Err(error),
    }
}

pub async fn fail(snapshot: &mut LibrarySnapshot, message: &str) -> laravel::Result<()> {
    update!(snapshot {
        status: LibrarySnapshot::FAILED,
        error: Some(message.to_owned()),
    })
    .await?;

    Ok(())
}

struct Reader<'a> {
    connection: SpotifyConnection,
    config: &'a Spotify,
}

impl Reader<'_> {
    async fn library(&mut self) -> Result<Library, SyncFailure> {
        let mut items = Vec::new();

        for entry in self.all("/me/tracks").await? {
            items.extend(track(SnapshotItem::SAVED_TRACK, &entry["track"], &entry["added_at"]));
        }
        for entry in self.all("/me/albums").await? {
            items.extend(album(&entry));
        }
        items.extend(self.followed_artists().await?);

        Ok(Library {
            items,
            playlists: self.playlists().await?,
        })
    }

    async fn playlists(&mut self) -> Result<Vec<Playlist>, SyncFailure> {
        let me = self.connection.spotify_user_id.clone();
        let mut playlists = Vec::new();

        for entry in self.all("/me/playlists").await? {
            let Some(id) = entry["id"].as_str() else {
                continue;
            };

            let owned = me.is_some() && entry["owner"]["id"].as_str() == me.as_deref();
            let mut readable = owned || entry["collaborative"].as_bool() == Some(true);
            // Spotify renamed `tracks` to `items` in February 2026 and older apps still receive the former.
            let total = entry["items"]["total"]
                .as_i64()
                .or_else(|| entry["tracks"]["total"].as_i64());

            let mut tracks = Vec::new();
            if readable {
                match self.all(&format!("/playlists/{id}/items")).await {
                    Ok(entries) => tracks = entries.iter().filter_map(playlist_track).collect(),
                    // One playlist Spotify won't share shouldn't cost the rest of the library.
                    Err(SyncFailure::Spotify(SpotifyError::InsufficientScope | SpotifyError::ApiStatus(404))) => {
                        readable = false;
                    }
                    Err(failure) => return Err(failure),
                }
            }

            playlists.push(Playlist {
                external_id: id.to_owned(),
                name: text(&entry["name"]).unwrap_or_else(|| "Untitled playlist".to_owned()),
                description: text(&entry["description"]),
                readable,
                reported_total: total.unwrap_or(0),
                tracks,
            });
        }

        Ok(playlists)
    }

    async fn all(&mut self, path: &str) -> Result<Vec<Value>, SyncFailure> {
        let mut items = Vec::new();
        let mut offset = 0;

        loop {
            let page = self.fetch(List::Offset(path, offset)).await?;
            items.extend(page.items);

            if !page.has_more {
                return Ok(items);
            }
            offset += api::PAGE_SIZE;
        }
    }

    async fn followed_artists(&mut self) -> Result<Vec<Item>, SyncFailure> {
        let mut artists = Vec::new();
        let mut after: Option<String> = None;

        loop {
            let page = self.fetch(List::Artists(after.as_deref())).await?;
            artists.extend(page.items.iter().filter_map(artist));

            match page.after {
                Some(cursor) if page.has_more => after = Some(cursor),
                _ => return Ok(artists),
            }
        }
    }

    /// Fetches one page, waiting out short rate limits.
    async fn fetch(&mut self, list: List<'_>) -> Result<Page, SyncFailure> {
        let mut retries = 0;

        loop {
            refresh_token_if_expiring(&mut self.connection, self.config).await?;
            let token = &self.connection.access_token;

            let result = match list {
                List::Offset(path, offset) => api::page(token, path, offset).await,
                List::Artists(after) => api::followed_artists(token, after).await,
            };

            match result {
                Err(SpotifyError::RateLimited { retry_after }) if retries < MAX_RATE_LIMIT_RETRIES => {
                    let wait = retry_after.map_or(5, |wait| wait.as_secs());
                    if wait > MAX_RATE_LIMIT_WAIT_SECS {
                        return Err(SpotifyError::RateLimited { retry_after }.into());
                    }

                    retries += 1;
                    task::sleep((wait as i64).seconds()).await;
                }
                result => return Ok(result?),
            }
        }
    }
}

fn playlist_track(entry: &Value) -> Option<Item> {
    // Spotify renamed `track` to `item` in February 2026 and older apps still receive the former.
    let item = match &entry["item"] {
        Value::Null => &entry["track"],
        item => item,
    };

    track(SnapshotItem::PLAYLIST_TRACK, item, &entry["added_at"])
}

fn track(kind: &'static str, track: &Value, added_at: &Value) -> Option<Item> {
    // Podcast episodes can sit in playlists but have nowhere to go in Apple Music's song catalog.
    if track["type"].as_str() == Some("episode") {
        return None;
    }

    Some(Item {
        kind,
        external_id: text(&track["id"]),
        isrc: text(&track["external_ids"]["isrc"]),
        name: text(&track["name"])?,
        artist_name: text(&track["artists"][0]["name"]),
        album_name: text(&track["album"]["name"]),
        added_at: text(added_at),
    })
}

fn album(entry: &Value) -> Option<Item> {
    let album = &entry["album"];

    Some(Item {
        kind: SnapshotItem::SAVED_ALBUM,
        external_id: text(&album["id"]),
        isrc: None,
        name: text(&album["name"])?,
        artist_name: text(&album["artists"][0]["name"]),
        album_name: None,
        added_at: text(&entry["added_at"]),
    })
}

fn artist(artist: &Value) -> Option<Item> {
    Some(Item {
        kind: SnapshotItem::FOLLOWED_ARTIST,
        external_id: text(&artist["id"]),
        isrc: None,
        name: text(&artist["name"])?,
        artist_name: None,
        album_name: None,
        added_at: None,
    })
}

fn text(value: &Value) -> Option<String> {
    value.as_str().filter(|text| !text.is_empty()).map(ToOwned::to_owned)
}

async fn store(snapshot: &mut LibrarySnapshot, library: Library) -> laravel::Result<()> {
    let snapshot_id = snapshot.id;

    db::transaction_with_attempts(3, async |_tx| {
        insert_items(snapshot_id, None, &library.items).await?;

        for playlist in &library.playlists {
            let stored = create!(SnapshotPlaylist {
                library_snapshot_id: snapshot_id,
                external_id: playlist.external_id.clone(),
                name: playlist.name.clone(),
                description: playlist.description.clone(),
                readable: playlist.readable,
                reported_total: playlist.reported_total,
            })
            .await?;

            insert_items(snapshot_id, Some(stored.id), &playlist.tracks).await?;
        }

        Ok(())
    })
    .await?;

    update!(snapshot {
        status: LibrarySnapshot::COMPLETE,
        error: None::<String>,
        completed_at: Some(laravel::now().timestamp()),
    })
    .await?;

    Ok(())
}

async fn insert_items(snapshot_id: i64, playlist_id: Option<i64>, items: &[Item]) -> laravel::Result<()> {
    for (chunk_index, chunk) in items.chunks(INSERT_CHUNK).enumerate() {
        let rows = chunk.iter().enumerate().map(|(index, item)| {
            row!(SnapshotItem {
                library_snapshot_id: snapshot_id,
                snapshot_playlist_id: playlist_id,
                kind: item.kind,
                position: (chunk_index * INSERT_CHUNK + index) as i64,
                external_id: item.external_id.clone(),
                isrc: item.isrc.clone(),
                name: item.name.clone(),
                artist_name: item.artist_name.clone(),
                album_name: item.album_name.clone(),
                added_at: item.added_at.clone(),
            })
        });

        SnapshotItem::insert(rows).await?;
    }

    Ok(())
}
