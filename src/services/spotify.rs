use std::time::Duration;

use laravel::http::client::{self, Backoff, Error as ClientError};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::services::Spotify;

const SPOTIFY_AUTHORIZE_URL: &str = "https://accounts.spotify.com/authorize";
const SPOTIFY_TOKEN_URL: &str = "https://accounts.spotify.com/api/token";
pub(crate) const SPOTIFY_API_BASE: &str = "https://api.spotify.com/v1";
const SPOTIFY_SCOPES: &str = "user-read-recently-played user-read-currently-playing playlist-modify-private playlist-modify-public playlist-read-private playlist-read-collaborative user-library-read user-follow-read user-library-modify user-follow-modify";

#[derive(Debug, thiserror::Error)]
pub enum SpotifyError {
    #[error("{0}")]
    Configuration(&'static str),
    #[error("Spotify authorization expired — please reconnect your account.")]
    AuthRevoked,
    #[error("Spotify access token was rejected (401).")]
    Unauthorized,
    #[error("Spotify connection is missing playlist permissions — reconnect Spotify in Rewind Settings.")]
    InsufficientScope,
    #[error("Spotify rate limit reached (429).")]
    RateLimited {
        /// How long Spotify said to stay away, from its `Retry-After` header.
        retry_after: Option<Duration>,
    },
    #[error("Spotify API returned HTTP {0}.")]
    ApiStatus(u16),
    #[error("Could not reach Spotify API.")]
    Network,
    #[error("Received an unexpected response format from Spotify.")]
    Decode,
}

#[derive(Debug, Deserialize)]
struct TokenErrorBody {
    error: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub expires_in: i64,
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub scope: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TrackSearchResponse {
    tracks: TrackPage,
}

#[derive(Debug, Deserialize)]
struct TrackPage {
    #[serde(default)]
    items: Vec<SpotifyTrack>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct SpotifyExternalUrls {
    pub spotify: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct SpotifyPlaylistTracksRef {
    #[serde(default)]
    pub total: u64,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct SpotifyPlaylist {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub public: Option<bool>,
    pub uri: String,
    pub external_urls: Option<SpotifyExternalUrls>,
    // Spotify renamed `tracks` to `items` in February 2026 and older apps may still receive the former...
    pub items: Option<SpotifyPlaylistTracksRef>,
    pub tracks: Option<SpotifyPlaylistTracksRef>,
}

impl SpotifyPlaylist {
    pub fn track_count(&self) -> Option<u64> {
        self.items.as_ref().or(self.tracks.as_ref()).map(|list| list.total)
    }

    pub fn spotify_url(&self) -> Option<&str> {
        self.external_urls.as_ref().and_then(|urls| urls.spotify.as_deref())
    }
}

#[derive(Debug, Deserialize)]
struct UserPlaylistsPage {
    #[serde(default)]
    items: Vec<SpotifyPlaylist>,
}

#[derive(Debug, Deserialize)]
struct AddTracksResponse {
    #[serde(default)]
    snapshot_id: String,
}

#[derive(Debug, Deserialize)]
struct AlbumSearchResponse {
    albums: AlbumPage,
}

#[derive(Debug, Deserialize)]
struct AlbumPage {
    #[serde(default)]
    items: Vec<SpotifyAlbum>,
}

#[derive(Debug, Deserialize)]
struct AlbumTrackPage {
    #[serde(default)]
    items: Vec<SpotifyAlbumTrack>,
}

#[derive(Debug, Deserialize)]
pub struct SpotifyAlbumTrack {
    pub name: String,
    pub duration_ms: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct SpotifyProfile {
    pub id: String,
    pub display_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RecentlyPlayedResponse {
    #[serde(default)]
    pub items: Vec<PlayHistoryItem>,
    pub cursors: Option<RecentlyPlayedCursors>,
}

#[derive(Debug, Deserialize)]
pub struct RecentlyPlayedCursors {
    pub after: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct PlayHistoryItem {
    pub played_at: String,
    pub track: SpotifyTrack,
}

#[derive(Debug, Deserialize)]
pub struct CurrentlyPlayingResponse {
    pub is_playing: bool,
    pub progress_ms: Option<i64>,
    pub item: Option<SpotifyTrack>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct SpotifyTrack {
    pub id: Option<String>,
    pub name: String,
    pub duration_ms: Option<i64>,
    #[serde(default)]
    pub artists: Vec<SpotifyArtist>,
    pub album: Option<SpotifyAlbum>,
    pub external_ids: Option<SpotifyExternalIds>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct SpotifyArtist {
    pub name: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct SpotifyAlbum {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub artists: Vec<SpotifyArtist>,
    #[serde(default)]
    pub images: Vec<SpotifyImage>,
}

pub const SPOTIFY_CDN_HOST: &str = "https://i.scdn.co/";
const SPOTIFY_IMAGE_640: &str = "/image/ab67616d0000b273";
const SPOTIFY_IMAGE_300: &str = "/image/ab67616d00001e02";
const TARGET_ARTWORK_WIDTH: u32 = 300;

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct SpotifyImage {
    pub url: String,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct SpotifyExternalIds {
    pub isrc: Option<String>,
}

impl SpotifyAlbum {
    /// Prefer Spotify's ~300px cover (smallest image at least 300px wide), falling back to the largest available.
    pub fn preferred_image_url(&self) -> Option<&str> {
        let sized: Vec<(&SpotifyImage, u32)> = self
            .images
            .iter()
            .filter_map(|image| image.width.or(image.height).map(|size| (image, size)))
            .collect();

        if sized.is_empty() {
            return self.images.first().map(|image| image.url.as_str());
        }

        sized
            .iter()
            .filter(|(_, size)| *size >= TARGET_ARTWORK_WIDTH)
            .min_by_key(|(_, size)| *size)
            .or_else(|| sized.iter().max_by_key(|(_, size)| *size))
            .map(|(image, _)| image.url.as_str())
    }
}

/// Spotify's CDN serves a 300px cover alongside its 640px one under a different image size prefix.
pub fn spotify_300px_url(url: &str) -> Option<String> {
    if url.starts_with(SPOTIFY_CDN_HOST) && url.contains(SPOTIFY_IMAGE_640) {
        Some(url.replacen(SPOTIFY_IMAGE_640, SPOTIFY_IMAGE_300, 1))
    } else {
        None
    }
}

impl SpotifyTrack {
    /// Use the primary artist so live sync matches Spotify Extended Streaming History; full list stays in raw_payload.
    pub fn primary_artist(&self) -> String {
        self.artists
            .first()
            .map(|artist| artist.name.clone())
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| "Unknown Artist".to_owned())
    }

    pub fn artwork_url(&self) -> Option<String> {
        self.album
            .as_ref()
            .and_then(SpotifyAlbum::preferred_image_url)
            .map(ToOwned::to_owned)
    }

    pub fn release_name(&self) -> Option<String> {
        self.album.as_ref().map(|album| album.name.clone())
    }

    pub fn isrc(&self) -> Option<String> {
        self.external_ids.as_ref().and_then(|ids| ids.isrc.clone())
    }
}

pub fn authorization_url(config: &Spotify, state: &str) -> Result<String, SpotifyError> {
    let client_id = config
        .client_id
        .as_deref()
        .filter(|v| !v.is_empty())
        .ok_or(SpotifyError::Configuration("SPOTIFY_CLIENT_ID is not configured"))?;

    let redirect_uri = config.redirect_uri();
    let encoded_redirect = percent_encode(&redirect_uri);
    let encoded_scopes = percent_encode(SPOTIFY_SCOPES);
    let encoded_state = percent_encode(state);

    Ok(format!(
        "{SPOTIFY_AUTHORIZE_URL}?response_type=code&client_id={client_id}&scope={encoded_scopes}&redirect_uri={encoded_redirect}&state={encoded_state}"
    ))
}

pub async fn exchange_code(config: &Spotify, code: &str) -> Result<TokenResponse, SpotifyError> {
    let (client_id, client_secret) = credentials(config)?;
    let redirect_uri = config.redirect_uri();

    let response = client::post(SPOTIFY_TOKEN_URL)
        .basic_auth(client_id, client_secret)
        .form([
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri.as_str()),
        ])
        .await
        .map_err(classify_client_error)?;

    check_token_status(&response)?;

    response.json().map_err(|_| SpotifyError::Decode)
}

pub async fn refresh_access_token(config: &Spotify, refresh_token: &str) -> Result<TokenResponse, SpotifyError> {
    let (client_id, client_secret) = credentials(config)?;

    let response = client::post(SPOTIFY_TOKEN_URL)
        .basic_auth(client_id, client_secret)
        .form([("grant_type", "refresh_token"), ("refresh_token", refresh_token)])
        .await
        .map_err(classify_client_error)?;

    check_token_status(&response)?;

    response.json().map_err(|_| SpotifyError::Decode)
}

/// An app-only token for catalog endpoints, such as search, that don't act on behalf of a user.
pub async fn client_credentials_token(config: &Spotify) -> Result<TokenResponse, SpotifyError> {
    let (client_id, client_secret) = credentials(config)?;

    let response = client::post(SPOTIFY_TOKEN_URL)
        .basic_auth(client_id, client_secret)
        .form([("grant_type", "client_credentials")])
        .await
        .map_err(classify_client_error)?;

    check_token_status(&response)?;

    response.json().map_err(|_| SpotifyError::Decode)
}

pub async fn search_albums(access_token: &str, query: &str) -> Result<Vec<SpotifyAlbum>, SpotifyError> {
    let response = client::get(format!("{SPOTIFY_API_BASE}/search"))
        .token(access_token)
        .accept_json()
        .query([("q", query), ("type", "album"), ("limit", "10")])
        .retry(3, Backoff::exponential(2.seconds()))
        .retry_when(|error, _attempt| is_transient(error))
        .await
        .map_err(classify_client_error)?;

    let search: AlbumSearchResponse = response.json().map_err(|_| SpotifyError::Decode)?;

    Ok(search.albums.items)
}

pub async fn album_tracks(access_token: &str, album_id: &str) -> Result<Vec<SpotifyAlbumTrack>, SpotifyError> {
    let response = client::get(format!("{SPOTIFY_API_BASE}/albums/{album_id}/tracks"))
        .token(access_token)
        .accept_json()
        .query([("limit", "50")])
        .retry(3, Backoff::exponential(2.seconds()))
        .retry_when(|error, _attempt| is_transient(error))
        .await
        .map_err(classify_client_error)?;

    let page: AlbumTrackPage = response.json().map_err(|_| SpotifyError::Decode)?;

    Ok(page.items)
}

pub async fn search_tracks(access_token: &str, query: &str, limit: usize) -> Result<Vec<SpotifyTrack>, SpotifyError> {
    let limit = limit.clamp(1, 10).to_string();
    let response = client::get(format!("{SPOTIFY_API_BASE}/search"))
        .token(access_token)
        .accept_json()
        .query([("q", query), ("type", "track"), ("limit", limit.as_str())])
        .await
        .map_err(classify_client_error)?;

    check_api_status(&response)?;

    let search: TrackSearchResponse = response.json().map_err(|_| SpotifyError::Decode)?;

    Ok(search.tracks.items)
}

pub async fn create_playlist(
    access_token: &str,
    name: &str,
    description: Option<&str>,
    public: bool,
) -> Result<SpotifyPlaylist, SpotifyError> {
    let body = serde_json::json!({
        "name": name,
        "description": description.unwrap_or(""),
        "public": public,
    });

    let response = client::post(format!("{SPOTIFY_API_BASE}/me/playlists"))
        .token(access_token)
        .accept_json()
        .json(body)
        .await
        .map_err(classify_client_error)?;

    check_api_status(&response)?;

    response.json().map_err(|_| SpotifyError::Decode)
}

pub async fn add_tracks_to_playlist(
    access_token: &str,
    playlist_id: &str,
    uris: &[String],
) -> Result<Option<String>, SpotifyError> {
    if uris.is_empty() {
        return Ok(None);
    }

    let encoded_id = percent_encode(playlist_id);
    let mut last_snapshot = None;

    // Spotify accepts at most 100 track URIs per request.
    for chunk in uris.chunks(100) {
        let response = client::post(format!("{SPOTIFY_API_BASE}/playlists/{encoded_id}/items"))
            .token(access_token)
            .accept_json()
            .json(serde_json::json!({ "uris": chunk }))
            .await
            .map_err(classify_client_error)?;

        check_api_status(&response)?;

        if let Ok(added) = response.json::<AddTracksResponse>()
            && !added.snapshot_id.is_empty()
        {
            last_snapshot = Some(added.snapshot_id);
        }
    }

    Ok(last_snapshot)
}

pub async fn user_playlists(access_token: &str, limit: usize) -> Result<Vec<SpotifyPlaylist>, SpotifyError> {
    let limit = limit.clamp(1, 50).to_string();
    let response = client::get(format!("{SPOTIFY_API_BASE}/me/playlists"))
        .token(access_token)
        .accept_json()
        .query([("limit", limit.as_str())])
        .await
        .map_err(classify_client_error)?;

    check_api_status(&response)?;

    let page: UserPlaylistsPage = response.json().map_err(|_| SpotifyError::Decode)?;

    Ok(page.items)
}

pub async fn current_user_profile(access_token: &str) -> Result<SpotifyProfile, SpotifyError> {
    let response = client::get(format!("{SPOTIFY_API_BASE}/me"))
        .token(access_token)
        .accept_json()
        .await
        .map_err(classify_client_error)?;

    check_api_status(&response)?;

    response.json().map_err(|_| SpotifyError::Decode)
}

pub async fn recently_played(
    access_token: &str,
    after_ms: Option<i64>,
) -> Result<RecentlyPlayedResponse, SpotifyError> {
    let mut request = client::get(format!("{SPOTIFY_API_BASE}/me/player/recently-played"))
        .token(access_token)
        .accept_json()
        .query([("limit", "50")]);

    if let Some(after) = after_ms {
        request = request.query([("after", after.to_string())]);
    }

    let response = request.await.map_err(classify_client_error)?;
    check_api_status(&response)?;

    response.json().map_err(|_| SpotifyError::Decode)
}

pub async fn currently_playing(access_token: &str) -> Result<Option<CurrentlyPlayingResponse>, SpotifyError> {
    let response = client::get(format!("{SPOTIFY_API_BASE}/me/player/currently-playing"))
        .token(access_token)
        .accept_json()
        .await
        .map_err(classify_client_error)?;

    if response.status() == 204 {
        return Ok(None);
    }

    check_api_status(&response)?;

    if response.text().trim().is_empty() {
        return Ok(None);
    }

    let raw: Value = response.json().map_err(|_| SpotifyError::Decode)?;
    if raw.get("currently_playing_type").and_then(Value::as_str) == Some("episode") {
        return Ok(None);
    }

    let payload: CurrentlyPlayingResponse = serde_json::from_value(raw).map_err(|_| SpotifyError::Decode)?;

    Ok(Some(payload))
}

fn check_token_status(response: &client::Response) -> Result<(), SpotifyError> {
    if response.successful() {
        return Ok(());
    }

    let status = response.status().as_u16();
    if status == 429 {
        return Err(rate_limited(response));
    }

    if status == 400 || status == 401 {
        let error_code = response.json::<TokenErrorBody>().ok().and_then(|body| body.error);

        return match error_code.as_deref() {
            Some("invalid_grant") => Err(SpotifyError::AuthRevoked),
            Some("invalid_client") => Err(SpotifyError::Configuration(
                "Spotify client credentials were rejected (invalid_client).",
            )),
            _ => Err(SpotifyError::ApiStatus(status)),
        };
    }

    Err(SpotifyError::ApiStatus(status))
}

pub(crate) fn check_api_status(response: &client::Response) -> Result<(), SpotifyError> {
    if response.successful() {
        return Ok(());
    }

    match response.status().as_u16() {
        401 => Err(SpotifyError::Unauthorized),
        403 => Err(SpotifyError::InsufficientScope),
        429 => Err(rate_limited(response)),
        code => Err(SpotifyError::ApiStatus(code)),
    }
}

pub(crate) fn classify_client_error(error: ClientError) -> SpotifyError {
    match error {
        ClientError::Connection(_) => SpotifyError::Network,
        ClientError::Status(response) => match response.status().as_u16() {
            401 => SpotifyError::Unauthorized,
            403 => SpotifyError::InsufficientScope,
            429 => rate_limited(&response),
            code => SpotifyError::ApiStatus(code),
        },
        ClientError::Decode(_) | ClientError::Invalid(_) => SpotifyError::Decode,
        _ => SpotifyError::Network,
    }
}

fn rate_limited(response: &client::Response) -> SpotifyError {
    SpotifyError::RateLimited {
        retry_after: response
            .header("retry-after")
            .and_then(|seconds| seconds.trim().parse().ok())
            .map(Duration::from_secs),
    }
}

// A 429 is not transient: Spotify's lockouts last hours, and every retry counts against the app.
fn is_transient(error: &ClientError) -> bool {
    match error {
        ClientError::Connection(_) => true,
        ClientError::Status(response) => matches!(response.status().as_u16(), 500..),
        _ => false,
    }
}

fn credentials(config: &Spotify) -> Result<(&str, &str), SpotifyError> {
    let client_id = config
        .client_id
        .as_deref()
        .filter(|v| !v.is_empty())
        .ok_or(SpotifyError::Configuration("SPOTIFY_CLIENT_ID is not configured"))?;
    let client_secret = config
        .client_secret
        .as_deref()
        .filter(|v| !v.is_empty())
        .ok_or(SpotifyError::Configuration("SPOTIFY_CLIENT_SECRET is not configured"))?;

    Ok((client_id, client_secret))
}

fn percent_encode(input: &str) -> String {
    let mut encoded = String::with_capacity(input.len());

    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(byte as char);
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }

    encoded
}
