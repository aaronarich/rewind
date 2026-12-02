use laravel::auth::Authenticated;
use laravel::db;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::http::guards::ApiTokens;
use crate::models::{Listen, NewListen, NowPlaying, NowPlayingTrack, User};

const MAX_BATCH_SIZE: usize = 1_000;
const MAX_FIELD_LEN: usize = 255;
const MAX_URL_LEN: usize = 1_024;
const MAX_RAW_PAYLOAD_BYTES: usize = 16_384;
const MAX_DURATION_MS: i64 = 86_400_000;
const MIN_LISTENED_AT_SECS: i64 = 946_684_800; // 2000-01-01T00:00:00Z
const MAX_FUTURE_SKEW_SECS: i64 = 600;

#[laravel::query]
pub struct ValidateTokenQuery {
    /// Legacy ListenBrainz query-param fallback; prefer the Authorization: Token header.
    pub token: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SubmitListensPayload {
    pub listen_type: String,
    #[serde(default)]
    pub payload: Vec<ListenBrainzItem>,
}

#[derive(Debug, Deserialize)]
pub struct ListenBrainzItem {
    pub listened_at: Option<i64>,
    pub track_metadata: TrackMetadata,
}

#[derive(Debug, Deserialize)]
pub struct TrackMetadata {
    pub artist_name: String,
    pub track_name: String,
    pub release_name: Option<String>,
    pub additional_info: Option<Value>,
}

/// ListenBrainz-compatible token validation endpoint (`GET /1/validate-token`).
pub async fn validate_token(Query(query): Query<ValidateTokenQuery>, request: Request) -> laravel::Result<Json<Value>> {
    let raw_token = ApiTokens::extract_token(&request)
        .map(ToOwned::to_owned)
        .or(query.token);

    let Some(token) = raw_token.filter(|t| !t.trim().is_empty()) else {
        return Ok(Json(json!({
            "code": 200,
            "message": "Token invalid.",
            "valid": false,
        })));
    };

    match ApiTokens::resolve_user(&token).await? {
        Some(user) => Ok(Json(json!({
            "code": 200,
            "message": "Token valid.",
            "valid": true,
            "user_name": user.username,
        }))),
        None => Ok(Json(json!({
            "code": 200,
            "message": "Token invalid.",
            "valid": false,
        }))),
    }
}

/// ListenBrainz-compatible listen submission endpoint (`POST /1/submit-listens`).
pub async fn submit_listens(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    let raw = request.content().or_abort(400)?;
    let body: SubmitListensPayload = match serde_json::from_slice(raw.as_ref()) {
        Ok(payload) => payload,
        Err(error) => return Ok(bad_request(format!("Invalid JSON payload: {error}"))),
    };

    if body.payload.is_empty() {
        return Ok(bad_request("Payload must contain at least one listen."));
    }

    if body.payload.len() > MAX_BATCH_SIZE {
        return Ok(bad_request(format!(
            "Payload cannot exceed {MAX_BATCH_SIZE} listens per request."
        )));
    }

    match body.listen_type.as_str() {
        "playing_now" => {
            if body.payload.len() != 1 {
                return Ok(bad_request("listen_type 'playing_now' expects exactly one item."));
            }

            let item = &body.payload[0];
            let (artist_name, track_name) = match validate_track_names(&item.track_metadata) {
                Ok(names) => names,
                Err(message) => return Ok(bad_request(message)),
            };

            let info = item.track_metadata.additional_info.as_ref();

            NowPlaying::set_for(
                user.id,
                NowPlayingTrack {
                    artist_name,
                    track_name,
                    release_name: clean_bounded(item.track_metadata.release_name.as_deref(), MAX_FIELD_LEN),
                    duration_ms: extract_duration_ms(info),
                    source: extract_source(info),
                    artwork_url: extract_artwork_url(info),
                },
            )
            .await?;

            Ok(Json(json!({ "status": "ok" })).into_response())
        }
        "single" | "import" => {
            if body.listen_type == "single" && body.payload.len() != 1 {
                return Ok(bad_request("listen_type 'single' expects exactly one item."));
            }

            let max_listened_at = laravel::now().timestamp().as_second() + MAX_FUTURE_SKEW_SECS;
            let mut prepared = Vec::with_capacity(body.payload.len());

            for (index, item) in body.payload.into_iter().enumerate() {
                let (artist_name, track_name) = match validate_track_names(&item.track_metadata) {
                    Ok(names) => names,
                    Err(message) => {
                        return Ok(bad_request(format!("payload[{index}]: {message}")));
                    }
                };

                let played_at = match parse_listened_at(item.listened_at, max_listened_at) {
                    Ok(ts) => ts,
                    Err(message) => {
                        return Ok(bad_request(format!("payload[{index}]: {message}")));
                    }
                };

                let raw_payload = match sanitize_raw_payload(item.track_metadata.additional_info) {
                    Ok(value) => value,
                    Err(message) => {
                        return Ok(bad_request(format!("payload[{index}]: {message}")));
                    }
                };
                let info = raw_payload.as_ref();

                prepared.push(NewListen {
                    user_id: user.id,
                    artist_name,
                    track_name,
                    release_name: clean_bounded(item.track_metadata.release_name.as_deref(), MAX_FIELD_LEN),
                    duration_ms: extract_duration_ms(info),
                    isrc: extract_string(info, "isrc", 32),
                    external_id: extract_string(info, "spotify_id", 128)
                        .or_else(|| extract_string(info, "recording_mbid", 128)),
                    source: extract_source(info),
                    played_at,
                    artwork_url: extract_artwork_url(info),
                    raw_payload,
                });
            }

            db::transaction(async |_tx| {
                for listen in prepared {
                    Listen::record(listen).await?;
                }

                Ok(())
            })
            .await?;

            Ok(Json(json!({ "status": "ok" })).into_response())
        }
        other => Ok(bad_request(format!(
            "Unsupported listen_type '{other}'. Expected 'single', 'import', or 'playing_now'."
        ))),
    }
}

fn bad_request(message: impl Into<String>) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({ "code": 400, "error": message.into() })),
    )
        .into_response()
}

fn validate_track_names(meta: &TrackMetadata) -> Result<(String, String), String> {
    let artist = meta.artist_name.trim();
    let track = meta.track_name.trim();

    if artist.is_empty() || track.is_empty() {
        return Err("artist_name and track_name are required.".to_owned());
    }

    if artist.chars().count() > MAX_FIELD_LEN || track.chars().count() > MAX_FIELD_LEN {
        return Err(format!(
            "artist_name and track_name must be at most {MAX_FIELD_LEN} characters."
        ));
    }

    Ok((artist.to_owned(), track.to_owned()))
}

fn parse_listened_at(value: Option<i64>, max_secs: i64) -> Result<Timestamp, String> {
    let secs = value.ok_or_else(|| "listened_at (Unix timestamp in seconds) is required.".to_owned())?;

    if secs < MIN_LISTENED_AT_SECS || secs > max_secs {
        return Err(
            "listened_at must be a valid Unix timestamp in seconds (not milliseconds or far in the future).".to_owned(),
        );
    }

    Timestamp::from_second(secs).map_err(|_| "listened_at is not a valid timestamp.".to_owned())
}

fn sanitize_raw_payload(value: Option<Value>) -> Result<Option<Value>, String> {
    let Some(value) = value else {
        return Ok(None);
    };

    let size = serde_json::to_vec(&value)
        .map(|bytes| bytes.len())
        .unwrap_or(usize::MAX);
    if size > MAX_RAW_PAYLOAD_BYTES {
        return Err(format!(
            "additional_info exceeds maximum size of {MAX_RAW_PAYLOAD_BYTES} bytes."
        ));
    }

    Ok(Some(value))
}

fn clean_bounded(value: Option<&str>, max_len: usize) -> Option<String> {
    let trimmed = value?.trim();
    if trimmed.is_empty() {
        return None;
    }

    Some(trimmed.chars().take(max_len).collect())
}

fn extract_duration_ms(info: Option<&Value>) -> Option<i64> {
    let info = info?;

    if let Some(ms) = info.get("duration_ms").and_then(Value::as_i64)
        && ms > 0
    {
        return Some(ms.min(MAX_DURATION_MS));
    }

    info.get("duration")
        .and_then(Value::as_i64)
        .filter(|secs| *secs > 0)
        .and_then(|secs| secs.checked_mul(1000))
        .map(|ms| ms.min(MAX_DURATION_MS))
}

fn extract_string(info: Option<&Value>, key: &str, max_len: usize) -> Option<String> {
    clean_bounded(info?.get(key).and_then(Value::as_str), max_len)
}

fn extract_artwork_url(info: Option<&Value>) -> Option<String> {
    let url = extract_string(info, "artwork_url", MAX_URL_LEN)?;

    if url.starts_with("https://") || url.starts_with("http://") {
        Some(url)
    } else {
        None
    }
}

fn extract_source(info: Option<&Value>) -> String {
    extract_string(info, "music_service_name", 32)
        .or_else(|| extract_string(info, "music_service", 32))
        .or_else(|| extract_string(info, "media_player", 32))
        .or_else(|| extract_string(info, "submission_client", 32))
        .unwrap_or_else(|| "listenbrainz".to_owned())
}
