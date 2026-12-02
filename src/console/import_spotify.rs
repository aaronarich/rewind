use std::path::PathBuf;

use laravel::console::{Console, command};
use laravel::db;
use laravel::model::FoundOrCreated;
use laravel::time::Timestamp;
use serde::Deserialize;

use crate::models::{Listen, NewListen, User};

const MAX_DURATION_MS: i64 = 86_400_000;
const CHUNK_SIZE: usize = 500;

#[derive(Debug, Deserialize)]
pub struct SpotifyExtendedEntry {
    pub ts: String,
    pub ms_played: i64,
    pub master_metadata_track_name: Option<String>,
    pub master_metadata_album_artist_name: Option<String>,
    pub master_metadata_album_album_name: Option<String>,
    pub spotify_track_uri: Option<String>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ImportOutcome {
    pub recorded: usize,
    pub skipped: usize,
}

pub async fn import_spotify_entries(
    user_id: i64,
    entries: Vec<SpotifyExtendedEntry>,
    min_ms: i64,
) -> laravel::Result<ImportOutcome> {
    let mut outcome = ImportOutcome::default();

    for chunk in entries.chunks(CHUNK_SIZE) {
        let chunk_outcome = db::transaction_with_attempts(3, async |_tx| {
            let mut recorded = 0usize;
            let mut skipped = 0usize;

            for entry in chunk {
                if entry.ms_played < min_ms {
                    skipped += 1;
                    continue;
                }

                let (Some(track_name), Some(artist_name)) = (
                    entry
                        .master_metadata_track_name
                        .as_deref()
                        .map(str::trim)
                        .filter(|v| !v.is_empty()),
                    entry
                        .master_metadata_album_artist_name
                        .as_deref()
                        .map(str::trim)
                        .filter(|v| !v.is_empty()),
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
                    user_id,
                    artist_name: artist_name.chars().take(255).collect(),
                    track_name: track_name.chars().take(255).collect(),
                    release_name: entry
                        .master_metadata_album_album_name
                        .as_deref()
                        .map(str::trim)
                        .filter(|v| !v.is_empty())
                        .map(|v| v.chars().take(255).collect()),
                    duration_ms: Some(entry.ms_played.clamp(1, MAX_DURATION_MS)),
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

            Ok(ImportOutcome { recorded, skipped })
        })
        .await?;

        outcome.recorded += chunk_outcome.recorded;
        outcome.skipped += chunk_outcome.skipped;
    }

    Ok(outcome)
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
    let normalized_username = username.trim().to_lowercase();

    let Some(user) = User::first_where(User::username.eq(&normalized_username)).await? else {
        console.error(format!("No user found with username `{normalized_username}`."));
        return Ok(1);
    };

    let bytes = tokio::fs::read(&path).await?;
    let entries: Vec<SpotifyExtendedEntry> = serde_json::from_slice(&bytes)?;

    let outcome = import_spotify_entries(user.id, entries, min_ms).await?;

    console.success(format!(
        "Imported {} listens for @{normalized_username} ({} skipped).",
        outcome.recorded, outcome.skipped
    ));

    Ok(0)
}
