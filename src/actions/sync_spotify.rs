use std::collections::HashMap;
use std::collections::hash_map::Entry;

use laravel::model::{FoundOrCreated, update};
use laravel::time::{Dates, Timestamp, ToSpan};
use laravel::{cache, db};

use crate::actions::artwork::mirror_spotify_artwork;
use crate::config::services::Spotify;
use crate::models::{Artwork, Listen, NewListen, NowPlaying, NowPlayingTrack, SpotifyConnection};
use crate::services::spotify::{self, CurrentlyPlayingResponse, SpotifyError};

/// How long recent plays may go unfetched while nothing changes, as a net under the track-change trigger.
const RECENT_PLAYS_INTERVAL: i64 = 120;
const PLAYBACK_DRIFT_TOLERANCE_SECS: i64 = 5;
const RATE_LIMIT_KEY: &str = "spotify-rate-limited";
const RATE_LIMIT_PAUSE_SECS: i64 = 120;

#[derive(Debug, Default)]
pub struct SyncOutcome {
    pub recorded: usize,
    pub skipped: usize,
    pub unparseable: usize,
}

pub async fn sync_spotify_connection(
    mut connection: SpotifyConnection,
    config: &Spotify,
) -> laravel::Result<SyncOutcome> {
    if !config.is_configured() || connection.needs_reauth {
        return Ok(SyncOutcome::default());
    }

    match run_sync(&mut connection, config).await {
        Ok(outcome) => Ok(outcome),
        Err(failure) => Err(record_failure(connection, failure).await),
    }
}

/// Checks what each connected account is playing right now. Runs every few seconds, so it makes one request per
/// account and fetches recent plays only when a track changes or they have not been fetched for a while.
pub async fn poll_spotify_connections(config: &Spotify) -> laravel::Result<()> {
    if !config.is_configured() || cache::has(RATE_LIMIT_KEY).await? {
        return Ok(());
    }

    for mut connection in SpotifyConnection::all().await? {
        if connection.needs_reauth {
            continue;
        }

        let user_id = connection.user_id;
        match run_poll(&mut connection, config).await {
            Ok(()) => {}
            Err(SyncFailure::Spotify(SpotifyError::RateLimited { .. })) => {
                tracing::warn!(user_id, "Spotify rate limit reached; pausing playback polling");
                cache::put(RATE_LIMIT_KEY, true, RATE_LIMIT_PAUSE_SECS.seconds()).await?;

                return Ok(());
            }
            Err(failure) => {
                let error = record_failure(connection, failure).await;
                tracing::warn!(user_id, error = %error, "failed polling Spotify playback");
            }
        }
    }

    Ok(())
}

async fn record_failure(mut connection: SpotifyConnection, failure: SyncFailure) -> laravel::Error {
    match failure {
        SyncFailure::Spotify(error) => {
            let needs_reauth = matches!(error, SpotifyError::AuthRevoked);
            let message = error.to_string();
            let _ = update!(connection {
                last_error: Some(message),
                needs_reauth,
            })
            .await;

            error.into()
        }
        SyncFailure::Internal(error) => {
            let _ = update!(connection {
                last_error: Some("Internal sync error — check server logs.".to_owned()),
            })
            .await;

            error
        }
    }
}

pub(crate) enum SyncFailure {
    Spotify(SpotifyError),
    Internal(laravel::Error),
}

impl From<SyncFailure> for laravel::Error {
    fn from(failure: SyncFailure) -> Self {
        match failure {
            SyncFailure::Spotify(error) => error.into(),
            SyncFailure::Internal(error) => error,
        }
    }
}

impl From<SpotifyError> for SyncFailure {
    fn from(error: SpotifyError) -> Self {
        Self::Spotify(error)
    }
}

impl From<laravel::Error> for SyncFailure {
    fn from(error: laravel::Error) -> Self {
        Self::Internal(error)
    }
}

async fn refresh_token_in_place(connection: &mut SpotifyConnection, config: &Spotify) -> Result<(), SyncFailure> {
    let now = laravel::now().timestamp();
    let refreshed = spotify::refresh_access_token(config, &connection.refresh_token).await?;
    let new_expires_at = now.plus(refreshed.expires_in.max(60).seconds());
    let new_refresh = refreshed
        .refresh_token
        .unwrap_or_else(|| connection.refresh_token.to_string());

    update!(*connection {
        access_token: refreshed.access_token,
        refresh_token: new_refresh,
        expires_at: new_expires_at,
        needs_reauth: false,
    })
    .await?;

    Ok(())
}

async fn run_sync(connection: &mut SpotifyConnection, config: &Spotify) -> Result<SyncOutcome, SyncFailure> {
    refresh_token_if_expiring(connection, config).await?;

    let outcome = record_recent_plays(connection, config).await?;

    match spotify::currently_playing(&connection.access_token).await {
        Ok(playback) => {
            apply_playback(connection.user_id, playback).await?;
        }
        Err(error) => {
            tracing::warn!(user_id = connection.user_id, error = %error, "failed checking Spotify currently-playing");
        }
    }

    Ok(outcome)
}

async fn run_poll(connection: &mut SpotifyConnection, config: &Spotify) -> Result<(), SyncFailure> {
    refresh_token_if_expiring(connection, config).await?;

    let playback = match spotify::currently_playing(&connection.access_token).await {
        Err(SpotifyError::Unauthorized) => {
            refresh_token_in_place(connection, config).await?;
            spotify::currently_playing(&connection.access_token).await?
        }
        result => result?,
    };

    let track_changed = apply_playback(connection.user_id, playback).await?;

    let due = laravel::now().timestamp().minus(RECENT_PLAYS_INTERVAL.seconds());
    let overdue = connection.last_synced_at.is_none_or(|synced_at| synced_at <= due);

    // A track change means the previous one has just finished, which is when Spotify adds it to recently-played.
    if track_changed || overdue || connection.last_error.is_some() {
        record_recent_plays(connection, config).await?;
    }

    Ok(())
}

pub(crate) async fn refresh_token_if_expiring(
    connection: &mut SpotifyConnection,
    config: &Spotify,
) -> Result<(), SyncFailure> {
    if connection.expires_at <= laravel::now().timestamp().plus(2.minutes()) {
        refresh_token_in_place(connection, config).await?;
    }

    Ok(())
}

async fn record_recent_plays(connection: &mut SpotifyConnection, config: &Spotify) -> Result<SyncOutcome, SyncFailure> {
    let recent = match spotify::recently_played(&connection.access_token, connection.last_cursor_ms).await {
        Ok(response) => response,
        Err(SpotifyError::Unauthorized) => {
            refresh_token_in_place(connection, config).await?;
            spotify::recently_played(&connection.access_token, connection.last_cursor_ms).await?
        }
        Err(error) => return Err(error.into()),
    };

    let user_id = connection.user_id;
    let initial_cursor_ms = connection.last_cursor_ms;
    let items = recent.items;

    let mut mirrored_artwork: HashMap<String, Option<String>> = HashMap::new();
    for item in &items {
        let artist_name = item.track.primary_artist();
        let release_name = item.track.release_name();
        if let Some(release) = release_name.as_deref().map(str::trim).filter(|name| !name.is_empty()) {
            let key = Artwork::key_for(&artist_name, release);
            if let Entry::Vacant(entry) = mirrored_artwork.entry(key) {
                let external_url = item.track.artwork_url();
                let url = mirror_spotify_artwork(&artist_name, Some(release), external_url.as_deref()).await;
                entry.insert(url);
            }
        }
    }

    let (outcome, mut newest_cursor_ms) = db::transaction_with_attempts(3, async |_tx| {
        let mut outcome = SyncOutcome::default();
        let mut newest_cursor_ms = initial_cursor_ms;

        for item in items.clone() {
            let Ok(played_at) = item.played_at.parse::<Timestamp>() else {
                outcome.unparseable += 1;
                tracing::warn!(
                    user_id,
                    played_at = %item.played_at,
                    track = %item.track.name,
                    "skipping Spotify track with unparseable played_at timestamp"
                );
                continue;
            };

            let played_ms = played_at.as_millisecond();
            newest_cursor_ms = Some(newest_cursor_ms.map_or(played_ms, |prev| prev.max(played_ms)));

            let artist_name = item.track.primary_artist();
            let release_name = item.track.release_name();
            let artwork_url = release_name
                .as_deref()
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .and_then(|release| {
                    mirrored_artwork
                        .get(&Artwork::key_for(&artist_name, release))
                        .cloned()
                        .flatten()
                })
                .or_else(|| item.track.artwork_url());

            let raw_payload = serde_json::to_value(&item).ok();
            let entry = NewListen {
                user_id,
                artist_name,
                track_name: item.track.name.clone(),
                release_name,
                duration_ms: item.track.duration_ms,
                isrc: item.track.isrc(),
                external_id: item.track.id.clone(),
                source: "spotify".to_owned(),
                played_at,
                artwork_url,
                raw_payload,
            };

            match Listen::record(entry).await? {
                FoundOrCreated::Created(_) => outcome.recorded += 1,
                FoundOrCreated::Found(_) => outcome.skipped += 1,
            }
        }

        Ok((outcome, newest_cursor_ms))
    })
    .await?;

    if outcome.unparseable == 0
        && let Some(after) = recent
            .cursors
            .and_then(|cursors| cursors.after)
            .and_then(|after| after.parse::<i64>().ok())
    {
        newest_cursor_ms = Some(newest_cursor_ms.map_or(after, |prev| prev.max(after)));
    }

    update!(*connection {
        last_cursor_ms: newest_cursor_ms,
        last_synced_at: Some(laravel::now().timestamp()),
        last_error: None::<String>,
        needs_reauth: false,
    })
    .await?;

    Ok(outcome)
}

/// Stores what Spotify says is playing and reports whether that is a different track than before.
async fn apply_playback(user_id: i64, playback: Option<CurrentlyPlayingResponse>) -> laravel::Result<bool> {
    let stored = NowPlaying::latest_for(user_id).await?;

    let playing = playback
        .filter(|playback| playback.is_playing)
        .and_then(|playback| playback.item.map(|track| (track, playback.progress_ms)));

    let Some((track, progress_ms)) = playing else {
        let was_playing = stored.is_some_and(|stored| stored.source == "spotify");
        if was_playing {
            NowPlaying::clear_for_source(user_id, "spotify").await?;
        }

        return Ok(was_playing);
    };

    let remaining_secs = match (track.duration_ms, progress_ms) {
        (Some(duration), Some(progress)) if duration > progress => ((duration - progress) / 1000).clamp(15, 1800),
        (Some(duration), _) if duration > 0 => (duration / 1000).clamp(30, 1800),
        _ => 180,
    };

    let now = laravel::now().timestamp();
    let started_at = now.minus(progress_ms.unwrap_or(0).max(0).milliseconds());
    let expires_at = now.plus(remaining_secs.seconds());

    let mut now_playing = NowPlayingTrack {
        artist_name: track.primary_artist(),
        track_name: track.name.clone(),
        release_name: track.release_name(),
        duration_ms: track.duration_ms,
        source: "spotify".to_owned(),
        artwork_url: track.artwork_url(),
    };

    let same_track = stored.as_ref().is_some_and(|stored| stored.is_track(&now_playing));

    // Polling the same track every few seconds would otherwise rewrite an identical row each time; only a seek or
    // a pause moves the expected end enough to be worth storing.
    let on_schedule = stored.as_ref().is_some_and(|stored| {
        stored.is_active()
            && (stored.expires_at.as_second() - expires_at.as_second()).abs() <= PLAYBACK_DRIFT_TOLERANCE_SECS
    });

    if !(same_track && on_schedule) {
        now_playing.artwork_url = mirror_spotify_artwork(
            &now_playing.artist_name,
            now_playing.release_name.as_deref(),
            now_playing.artwork_url.as_deref(),
        )
        .await;
        NowPlaying::set_between(user_id, now_playing, started_at, expires_at).await?;
    }

    Ok(!same_track)
}
