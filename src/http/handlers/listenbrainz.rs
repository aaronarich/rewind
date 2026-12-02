use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::http::guards::ApiTokens;
use crate::models::{Listen, NewListen, NowPlaying, NowPlayingTrack, User};

#[laravel::query]
pub struct ValidateTokenQuery {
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
        Err(error) => {
            return Ok((
                StatusCode::BAD_REQUEST,
                Json(json!({ "code": 400, "error": format!("Invalid JSON payload: {error}") })),
            )
                .into_response());
        }
    };

    if body.payload.is_empty() {
        return Ok((
            StatusCode::BAD_REQUEST,
            Json(json!({ "code": 400, "error": "Payload must contain at least one listen." })),
        )
            .into_response());
    }

    match body.listen_type.as_str() {
        "playing_now" => {
            let item = &body.payload[0];
            let artist_name = item.track_metadata.artist_name.trim();
            let track_name = item.track_metadata.track_name.trim();

            if artist_name.is_empty() || track_name.is_empty() {
                return Ok((
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "code": 400, "error": "artist_name and track_name are required." })),
                )
                    .into_response());
            }

            let info = item.track_metadata.additional_info.as_ref();

            NowPlaying::set_for(
                user.id,
                NowPlayingTrack {
                    artist_name: artist_name.to_owned(),
                    track_name: track_name.to_owned(),
                    release_name: clean_optional(item.track_metadata.release_name.as_deref()),
                    duration_ms: extract_duration_ms(info),
                    source: extract_source(info),
                    artwork_url: extract_string(info, "artwork_url"),
                },
            )
            .await?;

            Ok(Json(json!({ "status": "ok" })).into_response())
        }
        "single" | "import" => {
            if body.listen_type == "single" && body.payload.len() != 1 {
                return Ok((
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "code": 400, "error": "listen_type 'single' expects exactly one item." })),
                )
                    .into_response());
            }

            for item in body.payload {
                let artist_name = item.track_metadata.artist_name.trim();
                let track_name = item.track_metadata.track_name.trim();
                if artist_name.is_empty() || track_name.is_empty() {
                    continue;
                }

                let played_at = match item.listened_at {
                    Some(secs) => Timestamp::from_second(secs).unwrap_or_else(|_| laravel::now().timestamp()),
                    None => laravel::now().timestamp(),
                };

                let info = item.track_metadata.additional_info.as_ref();
                let listen = NewListen {
                    user_id: user.id,
                    artist_name: artist_name.to_owned(),
                    track_name: track_name.to_owned(),
                    release_name: clean_optional(item.track_metadata.release_name.as_deref()),
                    duration_ms: extract_duration_ms(info),
                    isrc: extract_string(info, "isrc"),
                    external_id: extract_string(info, "spotify_id").or_else(|| extract_string(info, "recording_mbid")),
                    source: extract_source(info),
                    played_at,
                    artwork_url: extract_string(info, "artwork_url"),
                    raw_payload: item.track_metadata.additional_info,
                };

                Listen::record(listen).await?;
            }

            Ok(Json(json!({ "status": "ok" })).into_response())
        }
        other => Ok((
            StatusCode::BAD_REQUEST,
            Json(json!({
                "code": 400,
                "error": format!("Unsupported listen_type '{other}'. Expected 'single', 'import', or 'playing_now'."),
            })),
        )
            .into_response()),
    }
}

fn clean_optional(value: Option<&str>) -> Option<String> {
    value.map(str::trim).filter(|v| !v.is_empty()).map(ToOwned::to_owned)
}

fn extract_duration_ms(info: Option<&Value>) -> Option<i64> {
    let info = info?;

    if let Some(ms) = info.get("duration_ms").and_then(Value::as_i64)
        && ms > 0
    {
        return Some(ms);
    }

    info.get("duration")
        .and_then(Value::as_i64)
        .filter(|secs| *secs > 0)
        .map(|secs| secs * 1000)
}

fn extract_string(info: Option<&Value>, key: &str) -> Option<String> {
    info?
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(ToOwned::to_owned)
}

fn extract_source(info: Option<&Value>) -> String {
    extract_string(info, "music_service_name")
        .or_else(|| extract_string(info, "music_service"))
        .or_else(|| extract_string(info, "media_player"))
        .or_else(|| extract_string(info, "submission_client"))
        .unwrap_or_else(|| "listenbrainz".to_owned())
}
