use laravel::db;
use laravel::model::{FoundOrCreated, update};
use laravel::time::{Dates, Timestamp, ToSpan};

use crate::config::services::Spotify;
use crate::models::{Listen, NewListen, NowPlaying, NowPlayingTrack, SpotifyConnection};
use crate::services::spotify::{self, SpotifyError};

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
        Err(SyncFailure::Spotify(error)) => {
            let needs_reauth = matches!(error, SpotifyError::AuthRevoked);
            let message = error.to_string();
            let _ = update!(connection {
                last_error: Some(message),
                needs_reauth,
            })
            .await;

            Err(error.into())
        }
        Err(SyncFailure::Internal(error)) => {
            let _ = update!(connection {
                last_error: Some("Internal sync error — check server logs.".to_owned()),
            })
            .await;

            Err(error)
        }
    }
}

enum SyncFailure {
    Spotify(SpotifyError),
    Internal(laravel::Error),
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
    let now = laravel::now().timestamp();

    if connection.expires_at <= now.plus(2.minutes()) {
        refresh_token_in_place(connection, config).await?;
    }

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

            let raw_payload = serde_json::to_value(&item).ok();
            let entry = NewListen {
                user_id,
                artist_name: item.track.primary_artist(),
                track_name: item.track.name.clone(),
                release_name: item.track.release_name(),
                duration_ms: item.track.duration_ms,
                isrc: item.track.isrc(),
                external_id: item.track.id.clone(),
                source: "spotify".to_owned(),
                played_at,
                artwork_url: item.track.artwork_url(),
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

    match spotify::currently_playing(&connection.access_token).await {
        Ok(Some(current)) if current.is_playing => {
            if let Some(track) = current.item {
                let remaining_secs = match (track.duration_ms, current.progress_ms) {
                    (Some(duration), Some(progress)) if duration > progress => {
                        ((duration - progress) / 1000).clamp(15, 1800)
                    }
                    (Some(duration), _) if duration > 0 => (duration / 1000).clamp(30, 1800),
                    _ => 180,
                };

                NowPlaying::set_for_with_ttl(
                    user_id,
                    NowPlayingTrack {
                        artist_name: track.primary_artist(),
                        track_name: track.name.clone(),
                        release_name: track.release_name(),
                        duration_ms: track.duration_ms,
                        source: "spotify".to_owned(),
                        artwork_url: track.artwork_url(),
                    },
                    remaining_secs,
                )
                .await?;
            }
        }
        Ok(_) => {
            NowPlaying::clear_for_source(user_id, "spotify").await?;
        }
        Err(error) => {
            tracing::warn!(user_id, error = %error, "failed checking Spotify currently-playing");
        }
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
