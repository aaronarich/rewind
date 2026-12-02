use laravel::http::client;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::services::Spotify;

const SPOTIFY_AUTHORIZE_URL: &str = "https://accounts.spotify.com/authorize";
const SPOTIFY_TOKEN_URL: &str = "https://accounts.spotify.com/api/token";
const SPOTIFY_API_BASE: &str = "https://api.spotify.com/v1";
const SPOTIFY_SCOPES: &str = "user-read-recently-played user-read-currently-playing";

#[derive(Debug, Deserialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub expires_in: i64,
    pub refresh_token: Option<String>,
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
    pub name: String,
    #[serde(default)]
    pub images: Vec<SpotifyImage>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct SpotifyImage {
    pub url: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct SpotifyExternalIds {
    pub isrc: Option<String>,
}

impl SpotifyTrack {
    pub fn primary_artist(&self) -> String {
        if self.artists.is_empty() {
            return "Unknown Artist".to_owned();
        }

        self.artists
            .iter()
            .map(|artist| artist.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub fn artwork_url(&self) -> Option<String> {
        self.album
            .as_ref()
            .and_then(|album| album.images.first())
            .map(|image| image.url.clone())
    }

    pub fn release_name(&self) -> Option<String> {
        self.album.as_ref().map(|album| album.name.clone())
    }

    pub fn isrc(&self) -> Option<String> {
        self.external_ids.as_ref().and_then(|ids| ids.isrc.clone())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SpotifyError {
    #[error("{0}")]
    Configuration(&'static str),
}

pub fn authorization_url(config: &Spotify, state: &str) -> laravel::Result<String> {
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

pub async fn exchange_code(config: &Spotify, code: &str) -> laravel::Result<TokenResponse> {
    let (client_id, client_secret) = credentials(config)?;
    let redirect_uri = config.redirect_uri();

    let token: TokenResponse = client::post(SPOTIFY_TOKEN_URL)
        .basic_auth(client_id, client_secret)
        .form([
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri.as_str()),
        ])
        .ensure_successful()
        .await?
        .json()?;

    Ok(token)
}

pub async fn refresh_access_token(config: &Spotify, refresh_token: &str) -> laravel::Result<TokenResponse> {
    let (client_id, client_secret) = credentials(config)?;

    let token: TokenResponse = client::post(SPOTIFY_TOKEN_URL)
        .basic_auth(client_id, client_secret)
        .form([("grant_type", "refresh_token"), ("refresh_token", refresh_token)])
        .ensure_successful()
        .await?
        .json()?;

    Ok(token)
}

pub async fn current_user_profile(access_token: &str) -> laravel::Result<SpotifyProfile> {
    let profile: SpotifyProfile = client::get(format!("{SPOTIFY_API_BASE}/me"))
        .token(access_token)
        .accept_json()
        .ensure_successful()
        .await?
        .json()?;

    Ok(profile)
}

pub async fn recently_played(access_token: &str, after_ms: Option<i64>) -> laravel::Result<RecentlyPlayedResponse> {
    let mut request = client::get(format!("{SPOTIFY_API_BASE}/me/player/recently-played"))
        .token(access_token)
        .accept_json()
        .query([("limit", "50")])
        .ensure_successful();

    if let Some(after) = after_ms {
        request = request.query([("after", after.to_string())]);
    }

    let response: RecentlyPlayedResponse = request.await?.json()?;

    Ok(response)
}

pub async fn currently_playing(access_token: &str) -> laravel::Result<Option<CurrentlyPlayingResponse>> {
    let response = client::get(format!("{SPOTIFY_API_BASE}/me/player/currently-playing"))
        .token(access_token)
        .accept_json()
        .await?;

    if response.status() == 204 || response.text().trim().is_empty() {
        return Ok(None);
    }

    let response = response.ensure_successful()?;

    let raw: Value = response.json()?;
    if raw.get("currently_playing_type").and_then(Value::as_str) == Some("episode") {
        return Ok(None);
    }

    let payload: CurrentlyPlayingResponse = serde_json::from_value(raw)?;

    Ok(Some(payload))
}

fn credentials(config: &Spotify) -> laravel::Result<(&str, &str)> {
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
