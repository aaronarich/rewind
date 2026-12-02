use laravel::config::Section;
use laravel::console::{Console, command};

use crate::actions::sync_spotify::sync_spotify_connection;
use crate::config::services::Spotify;
use crate::models::SpotifyConnection;

/// Sync recently played tracks for all connected Spotify accounts.
#[command("rewind:sync-spotify")]
pub async fn sync_spotify(spotify: Section<Spotify>, console: &mut Console) -> laravel::Result<()> {
    if !spotify.is_configured() {
        console.warn("SPOTIFY_CLIENT_ID and SPOTIFY_CLIENT_SECRET are not configured.");
        return Ok(());
    }

    let connections = SpotifyConnection::all().await?;
    if connections.is_empty() {
        console.info("No Spotify connections found.");
        return Ok(());
    }

    let mut total_recorded = 0usize;
    let mut total_skipped = 0usize;

    for connection in connections {
        let label = connection
            .display_name
            .clone()
            .unwrap_or_else(|| format!("user #{}", connection.user_id));

        match sync_spotify_connection(connection, &spotify).await {
            Ok(outcome) => {
                total_recorded += outcome.recorded;
                total_skipped += outcome.skipped;
                console.info(format!(
                    "Synced {label}: {} recorded, {} skipped.",
                    outcome.recorded, outcome.skipped
                ));
            }
            Err(error) => {
                console.error(format!("Failed syncing {label}: {error}"));
            }
        }
    }

    console.success(format!(
        "Spotify sync finished ({total_recorded} recorded, {total_skipped} already stored)."
    ));

    Ok(())
}
