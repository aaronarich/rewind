use laravel::auth::Authenticated;
use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::config::services::Spotify;
use crate::models::{ApiToken, SpotifyConnection, User};

#[derive(Serialize)]
struct SpotifyStatusProps {
    configured: bool,
    connected: bool,
    needs_reauth: bool,
    playlist_scopes: bool,
    display_name: Option<String>,
    last_synced_at: Option<laravel::time::Timestamp>,
    last_error: Option<String>,
}

#[derive(Serialize)]
struct EndpointUrlsProps {
    listenbrainz_base: String,
    mcp_endpoint: String,
    public_recent: String,
    public_now_playing: String,
    public_stats: String,
}

pub async fn show(Authenticated(user): Authenticated<User>, spotify_config: Section<Spotify>) -> laravel::Result<Page> {
    let tokens = ApiToken::query()
        .filter(ApiToken::user_id.eq(user.id))
        .order_by(ApiToken::created_at.desc())
        .order_by(ApiToken::id.desc())
        .get()
        .await?;

    let connection = SpotifyConnection::first_where(SpotifyConnection::user_id.eq(user.id)).await?;

    let spotify = SpotifyStatusProps {
        configured: spotify_config.is_configured(),
        connected: connection.is_some(),
        needs_reauth: connection.as_ref().is_some_and(|c| c.needs_reauth),
        playlist_scopes: connection.as_ref().is_some_and(SpotifyConnection::has_playlist_scopes),
        display_name: connection.as_ref().and_then(|c| c.display_name.clone()),
        last_synced_at: connection.as_ref().and_then(|c| c.last_synced_at),
        last_error: connection.and_then(|c| c.last_error),
    };

    let base = laravel::config().app.url.trim_end_matches('/').to_owned();
    let username = &user.username;
    let endpoints = EndpointUrlsProps {
        listenbrainz_base: base.clone(),
        mcp_endpoint: format!("{base}/mcp"),
        public_now_playing: format!("{base}/api/users/{username}/now-playing"),
        public_recent: format!("{base}/api/users/{username}/recent"),
        public_stats: format!("{base}/api/users/{username}/stats?range=30d"),
    };

    Ok(inertia::render(
        "Settings",
        props! {
            tokens,
            spotify,
            endpoints,
            public_profile => user.public_profile,
        },
    ))
}
