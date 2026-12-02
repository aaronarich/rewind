use laravel::model::{FoundOrCreated, update};
use laravel::time::{Dates, Timestamp, ToSpan};

use crate::config::services::Spotify;
use crate::models::{Listen, NewListen, NowPlaying, NowPlayingTrack, SpotifyConnection};
use crate::services::spotify;

#[derive(Debug, Default)]
pub struct SyncOutcome {
    pub recorded: usize,
    pub skipped: usize,
}

pub async fn sync_spotify_connection(
    mut connection: SpotifyConnection,
    config: &Spotify,
) -> laravel::Result<SyncOutcome> {
    if !config.is_configured() {
        return Ok(SyncOutcome::default());
    }

    let result = run_sync(&mut connection, config).await;

    if let Err(ref error) = result {
        let message = error.to_string();
        let _ = update!(connection {
            last_error: Some(message)
        })
        .await;
    }

    result
}

async fn run_sync(connection: &mut SpotifyConnection, config: &Spotify) -> laravel::Result<SyncOutcome> {
    let now = laravel::now().timestamp();

    if connection.expires_at <= now.plus(2.minutes()) {
        let refreshed = spotify::refresh_access_token(config, &connection.refresh_token).await?;
        let new_expires_at = now.plus(refreshed.expires_in.max(60).seconds());
        let new_refresh = refreshed
            .refresh_token
            .unwrap_or_else(|| connection.refresh_token.to_string());

        update!(*connection {
            access_token: refreshed.access_token,
            refresh_token: new_refresh,
            expires_at: new_expires_at,
        })
        .await?;
    }

    let recent = spotify::recently_played(&connection.access_token, connection.last_cursor_ms).await?;

    let mut outcome = SyncOutcome::default();
    let mut newest_cursor_ms = connection.last_cursor_ms;

    for item in recent.items {
        let Ok(played_at) = item.played_at.parse::<Timestamp>() else {
            continue;
        };

        let played_ms = played_at.as_millisecond();
        newest_cursor_ms = Some(newest_cursor_ms.map_or(played_ms, |prev| prev.max(played_ms)));

        let raw_payload = serde_json::to_value(&item).ok();
        let entry = NewListen {
            user_id: connection.user_id,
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

    if let Some(after) = recent
        .cursors
        .and_then(|cursors| cursors.after)
        .and_then(|after| after.parse::<i64>().ok())
    {
        newest_cursor_ms = Some(newest_cursor_ms.map_or(after, |prev| prev.max(after)));
    }

    if let Ok(Some(current)) = spotify::currently_playing(&connection.access_token).await
        && current.is_playing
        && let Some(track) = current.item
    {
        NowPlaying::set_for(
            connection.user_id,
            NowPlayingTrack {
                artist_name: track.primary_artist(),
                track_name: track.name.clone(),
                release_name: track.release_name(),
                duration_ms: track.duration_ms,
                source: "spotify".to_owned(),
                artwork_url: track.artwork_url(),
            },
        )
        .await?;
    }

    update!(*connection {
        last_cursor_ms: newest_cursor_ms,
        last_synced_at: Some(laravel::now().timestamp()),
        last_error: None::<String>,
    })
    .await?;

    Ok(outcome)
}
