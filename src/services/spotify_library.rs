//! The Spotify library endpoints a transfer reads from and writes to.

use laravel::http::client;
use serde::Deserialize;
use serde_json::Value;

use crate::services::spotify::{SPOTIFY_API_BASE, SpotifyError, check_api_status, classify_client_error};

pub const PAGE_SIZE: usize = 50;

pub struct Page {
    pub items: Vec<Value>,
    pub has_more: bool,
    /// The cursor for followed artists, which are not paged by offset.
    pub after: Option<String>,
}

/// One page of an offset-paged list such as `/me/tracks`.
pub async fn page(access_token: &str, path: &str, offset: usize) -> Result<Page, SpotifyError> {
    let body = get(
        access_token,
        path,
        &[("limit", PAGE_SIZE.to_string()), ("offset", offset.to_string())],
    )
    .await?;

    Ok(to_page(&body))
}

pub async fn followed_artists(access_token: &str, after: Option<&str>) -> Result<Page, SpotifyError> {
    let mut query = vec![("type", "artist".to_owned()), ("limit", PAGE_SIZE.to_string())];
    if let Some(after) = after {
        query.push(("after", after.to_owned()));
    }

    let body = get(access_token, "/me/following", &query).await?;

    Ok(to_page(&body["artists"]))
}

async fn get(access_token: &str, path: &str, query: &[(&str, String)]) -> Result<Value, SpotifyError> {
    let response = client::get(format!("{SPOTIFY_API_BASE}{path}"))
        .token(access_token)
        .accept_json()
        .query(
            query
                .iter()
                .map(|(key, value)| (*key, value.as_str()))
                .collect::<Vec<_>>(),
        )
        .await
        .map_err(classify_client_error)?;

    check_api_status(&response)?;

    response.json().map_err(|_| SpotifyError::Decode)
}

/// The most URIs Spotify accepts in one save.
pub const SAVE_LIMIT: usize = 40;

/// Saves tracks and albums, and follows artists.
pub async fn save(access_token: &str, uris: &[String]) -> Result<(), SpotifyError> {
    let response = client::put(format!("{SPOTIFY_API_BASE}/me/library"))
        .token(access_token)
        .accept_json()
        .query([("uris", uris.join(",").as_str())])
        .await
        .map_err(classify_client_error)?;

    check_api_status(&response)
}

#[derive(Deserialize)]
pub struct FoundArtist {
    pub id: String,
    pub name: String,
}

pub async fn search_artists(access_token: &str, query: &str) -> Result<Vec<FoundArtist>, SpotifyError> {
    let body = get(
        access_token,
        "/search",
        &[
            ("q", query.to_owned()),
            ("type", "artist".to_owned()),
            ("limit", "10".to_owned()),
        ],
    )
    .await?;

    serde_json::from_value(body["artists"]["items"].clone()).map_err(|_| SpotifyError::Decode)
}

fn to_page(body: &Value) -> Page {
    Page {
        items: body["items"].as_array().cloned().unwrap_or_default(),
        has_more: body["next"].is_string(),
        after: body["cursors"]["after"].as_str().map(ToOwned::to_owned),
    }
}
