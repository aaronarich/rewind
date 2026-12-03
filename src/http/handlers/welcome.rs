use laravel::auth::Auth;
use laravel::config::Section;
use laravel::db;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::config::services::Rewind;
use crate::http::handlers::dashboard;
use crate::models::User;

#[derive(Serialize, db::FromRow)]
struct SampleTrack {
    #[serde(skip)]
    user_id: i64,
    username: String,
    artist: String,
    track: String,
    album: Option<String>,
    source: String,
}

/// A random scrobble from a public profile, shown in the homepage's API preview.
async fn random_public_track() -> laravel::Result<Option<SampleTrack>> {
    // Seeks from a random id instead of sorting the whole table with ORDER BY RANDOM()...
    db::query!(
        "SELECT users.id AS user_id, users.username AS username, listens.artist_name AS artist, listens.track_name AS track,
                listens.release_name AS album, listens.source AS source
         FROM listens
         JOIN users ON users.id = listens.user_id
         WHERE users.public_profile = 1
           AND listens.id >= (SELECT ABS(RANDOM()) % MAX(id) + 1 FROM listens)
         ORDER BY listens.id
         LIMIT 1"
    )
    .select_one_as::<SampleTrack>()
    .await
}

#[derive(Serialize, db::FromRow)]
struct RecentTrack {
    artist: String,
    track: String,
}

async fn recent_tracks(user_id: i64) -> laravel::Result<Vec<RecentTrack>> {
    db::query!(
        "SELECT artist_name AS artist, track_name AS track
         FROM listens
         WHERE user_id = {user_id}
         ORDER BY played_at DESC
         LIMIT 5"
    )
    .select_as::<RecentTrack>()
    .await
}

pub async fn show(auth: Auth<User>, rewind: Section<Rewind>) -> laravel::Result<Response> {
    if auth.check().await? {
        return Ok(redirect!(dashboard::show).into_response());
    }

    let sample_track = random_public_track().await?;
    let recent_tracks = match &sample_track {
        Some(sample) => recent_tracks(sample.user_id).await?,
        None => Vec::new(),
    };

    Ok(inertia::render(
        "Welcome",
        props! {
            allow_registration => rewind.allow_registration,
            sample_track => sample_track,
            recent_tracks => recent_tracks,
        },
    )
    .into_response())
}
