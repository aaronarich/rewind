use std::path::PathBuf;

use laravel::console::{Console, command};
use laravel::model::FoundOrCreated;
use laravel::time::Timestamp;
use serde::Deserialize;

use crate::models::{Listen, NewListen, User};

#[derive(Deserialize)]
struct SpotifyExtendedEntry {
    ts: String,
    ms_played: i64,
    master_metadata_track_name: Option<String>,
    master_metadata_album_artist_name: Option<String>,
    master_metadata_album_album_name: Option<String>,
    spotify_track_uri: Option<String>,
}

/// Import a Spotify Extended Streaming History JSON file for a user.
#[command("rewind:import-spotify")]
pub async fn import_spotify(
    /// Username of the Rewind account to import plays into.
    username: String,
    /// Path to a Spotify Streaming_History_Audio_*.json file.
    path: PathBuf,
    /// Minimum milliseconds played for a track to count as a scrobble.
    #[arg(long, default_value_t = 30_000)]
    min_ms: i64,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(user) = User::first_where(User::username.eq(&username)).await? else {
        console.error(format!("No user found with username `{username}`."));
        return Ok(1);
    };

    let bytes = tokio::fs::read(&path).await?;
    let entries: Vec<SpotifyExtendedEntry> = serde_json::from_slice(&bytes)?;

    let mut recorded = 0usize;
    let mut skipped = 0usize;

    for entry in entries {
        if entry.ms_played < min_ms {
            skipped += 1;
            continue;
        }

        let (Some(track_name), Some(artist_name)) = (
            entry.master_metadata_track_name,
            entry.master_metadata_album_artist_name,
        ) else {
            skipped += 1;
            continue;
        };

        let Ok(played_at) = entry.ts.parse::<Timestamp>() else {
            skipped += 1;
            continue;
        };

        let external_id = entry
            .spotify_track_uri
            .as_deref()
            .and_then(|uri| uri.strip_prefix("spotify:track:"))
            .map(ToOwned::to_owned);

        let listen = NewListen {
            user_id: user.id,
            artist_name,
            track_name,
            release_name: entry.master_metadata_album_album_name,
            duration_ms: Some(entry.ms_played),
            isrc: None,
            external_id,
            source: "spotify_import".to_owned(),
            played_at,
            artwork_url: None,
            raw_payload: None,
        };

        match Listen::record(listen).await? {
            FoundOrCreated::Created(_) => recorded += 1,
            FoundOrCreated::Found(_) => skipped += 1,
        }
    }

    console.success(format!(
        "Imported {recorded} listens for @{username} ({skipped} skipped)."
    ));

    Ok(0)
}
