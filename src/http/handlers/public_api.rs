use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::actions::stats::{StatsRange, compute_stats_cached};
use crate::models::{Listen, NowPlaying, User};

const PUBLIC_CACHE_CONTROL: &str = "public, max-age=30, stale-while-revalidate=60";

#[laravel::query]
pub struct RecentQuery {
    #[default = 20]
    #[validate(min_value(1), max_value(100))]
    pub limit: u64,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u64,
}

#[laravel::query]
pub struct StatsQuery {
    pub range: Option<String>,
    #[default = 10]
    #[validate(min_value(1), max_value(50))]
    pub limit: i64,
}

#[derive(Serialize)]
struct PublicListen {
    artist: String,
    track: String,
    album: Option<String>,
    duration_ms: Option<i64>,
    isrc: Option<String>,
    source: String,
    artwork_url: Option<String>,
    played_at: laravel::time::Timestamp,
}

impl From<Listen> for PublicListen {
    fn from(listen: Listen) -> Self {
        Self {
            artist: listen.artist_name,
            track: listen.track_name,
            album: listen.release_name,
            duration_ms: listen.duration_ms,
            isrc: listen.isrc,
            source: listen.source,
            artwork_url: listen.artwork_url,
            played_at: listen.played_at,
        }
    }
}

pub async fn now_playing(Params(username): Params<String>) -> laravel::Result<Response> {
    let user = find_public_user(&username).await?;
    let active = NowPlaying::active_for(user.id).await?;

    let body = match active {
        Some(track) => json!({
            "username": user.username,
            "playing": true,
            "track": {
                "artist": track.artist_name,
                "track": track.track_name,
                "album": track.release_name,
                "duration_ms": track.duration_ms,
                "source": track.source,
                "artwork_url": track.artwork_url,
                "started_at": track.started_at,
                "expires_at": track.expires_at,
            },
        }),
        None => json!({
            "username": user.username,
            "playing": false,
            "track": null,
        }),
    };

    Ok(Json(body).with_header("cache-control", PUBLIC_CACHE_CONTROL))
}

pub async fn recent(Params(username): Params<String>, Query(query): Query<RecentQuery>) -> laravel::Result<Response> {
    let user = find_public_user(&username).await?;

    let base = Listen::query().filter(Listen::user_id.eq(user.id));
    let total = base.count().await?;
    let rows = base
        .order_by(Listen::played_at.desc())
        .order_by(Listen::id.desc())
        .for_page(query.page, query.limit)
        .get()
        .await?;

    let listens: Vec<PublicListen> = rows.into_iter().map(PublicListen::from).collect();

    Ok(Json(json!({
        "username": user.username,
        "page": query.page,
        "limit": query.limit,
        "total": total,
        "listens": listens,
    }))
    .with_header("cache-control", PUBLIC_CACHE_CONTROL))
}

pub async fn stats(Params(username): Params<String>, Query(query): Query<StatsQuery>) -> laravel::Result<Response> {
    let user = find_public_user(&username).await?;
    let range = StatsRange::parse(query.range.as_deref());
    let stats = compute_stats_cached(user.id, range, query.limit).await?;

    Ok(Json(json!({
        "username": user.username,
        "stats": stats,
    }))
    .with_header("cache-control", PUBLIC_CACHE_CONTROL))
}

async fn find_public_user(username: &str) -> laravel::Result<User> {
    let normalized = username.to_lowercase();

    User::query()
        .filter(User::username.eq(normalized) & User::public_profile.eq(true))
        .first_or_fail()
        .await
}
