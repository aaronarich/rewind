use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::actions::stats::{ListeningStats, RankedAlbum, RankedArtist, RankedTrack, StatsRange, compute_stats_cached};
use crate::models::{Listen, NowPlaying, User};

const PUBLIC_CACHE_CONTROL: &str = "public, max-age=30, stale-while-revalidate=60";
// Now playing is polled every ten seconds, so a longer cache would only make it look stale.
const NOW_PLAYING_CACHE_CONTROL: &str = "public, max-age=10";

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
    pub sections: Option<String>,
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

#[derive(Serialize)]
struct PublicRankedArtist {
    artist: String,
    plays: i64,
}

impl From<RankedArtist> for PublicRankedArtist {
    fn from(item: RankedArtist) -> Self {
        Self {
            artist: item.artist_name,
            plays: item.plays,
        }
    }
}

#[derive(Serialize)]
struct PublicRankedTrack {
    artist: String,
    track: String,
    album: Option<String>,
    artwork_url: Option<String>,
    plays: i64,
}

impl From<RankedTrack> for PublicRankedTrack {
    fn from(item: RankedTrack) -> Self {
        Self {
            artist: item.artist_name,
            track: item.track_name,
            album: item.release_name,
            artwork_url: item.artwork_url,
            plays: item.plays,
        }
    }
}

#[derive(Serialize)]
struct PublicRankedAlbum {
    artist: String,
    album: String,
    artwork_url: Option<String>,
    plays: i64,
}

impl From<RankedAlbum> for PublicRankedAlbum {
    fn from(item: RankedAlbum) -> Self {
        Self {
            artist: item.artist_name,
            album: item.release_name,
            artwork_url: item.artwork_url,
            plays: item.plays,
        }
    }
}

#[derive(Clone, Copy)]
struct StatsSections {
    totals: bool,
    top_artists: bool,
    top_tracks: bool,
    top_albums: bool,
}

impl StatsSections {
    fn all() -> Self {
        Self {
            totals: true,
            top_artists: true,
            top_tracks: true,
            top_albums: true,
        }
    }

    fn parse(raw: Option<&str>) -> Self {
        let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
            return Self::all();
        };

        let mut sections = Self {
            totals: false,
            top_artists: false,
            top_tracks: false,
            top_albums: false,
        };
        let mut matched = false;

        for token in raw.split(',') {
            match token.trim().to_ascii_lowercase().as_str() {
                "totals" | "summary" => {
                    sections.totals = true;
                    matched = true;
                }
                "top_artists" | "artists" => {
                    sections.top_artists = true;
                    matched = true;
                }
                "top_tracks" | "tracks" => {
                    sections.top_tracks = true;
                    matched = true;
                }
                "top_albums" | "albums" => {
                    sections.top_albums = true;
                    matched = true;
                }
                _ => {}
            }
        }

        if matched { sections } else { Self::all() }
    }
}

#[derive(Serialize)]
struct PublicStats {
    range: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    total_listens: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unique_artists: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unique_tracks: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    total_listening_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_artists: Option<Vec<PublicRankedArtist>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_tracks: Option<Vec<PublicRankedTrack>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_albums: Option<Vec<PublicRankedAlbum>>,
}

impl PublicStats {
    fn from_stats(stats: ListeningStats, sections: StatsSections) -> Self {
        Self {
            range: stats.range,
            total_listens: sections.totals.then_some(stats.total_listens),
            unique_artists: sections.totals.then_some(stats.unique_artists),
            unique_tracks: sections.totals.then_some(stats.unique_tracks),
            total_listening_ms: sections.totals.then_some(stats.total_listening_ms),
            top_artists: sections
                .top_artists
                .then(|| stats.top_artists.into_iter().map(PublicRankedArtist::from).collect()),
            top_tracks: sections
                .top_tracks
                .then(|| stats.top_tracks.into_iter().map(PublicRankedTrack::from).collect()),
            top_albums: sections
                .top_albums
                .then(|| stats.top_albums.into_iter().map(PublicRankedAlbum::from).collect()),
        }
    }
}

pub async fn now_playing(Params(username): Params<String>) -> laravel::Result<Response> {
    let user = User::find_public(&username).await?;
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
            "last_listen": null,
        }),
        None => {
            let last_listen = Listen::query()
                .filter(Listen::user_id.eq(user.id))
                .order_by(Listen::played_at.desc())
                .order_by(Listen::id.desc())
                .first()
                .await?
                .map(PublicListen::from);

            json!({
                "username": user.username,
                "playing": false,
                "track": null,
                "last_listen": last_listen,
            })
        }
    };

    Ok(Json(body).with_header("cache-control", NOW_PLAYING_CACHE_CONTROL))
}

pub async fn recent(Params(username): Params<String>, Query(query): Query<RecentQuery>) -> laravel::Result<Response> {
    let user = User::find_public(&username).await?;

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

pub async fn stats(
    Params(username): Params<String>,
    Query(query): Query<StatsQuery>,
    request: Request,
) -> laravel::Result<Response> {
    let user = User::find_public(&username).await?;
    let range = StatsRange::parse(query.range.as_deref());
    let sections = StatsSections::parse(query.sections.as_deref());
    let stats = compute_stats_cached(user.id, range, query.limit).await?;
    let public_stats = PublicStats::from_stats(stats, sections);

    json_with_etag(
        &request,
        &json!({
            "username": user.username,
            "stats": public_stats,
        }),
        PUBLIC_CACHE_CONTROL,
    )
}

fn json_with_etag(
    request: &Request,
    payload: &impl Serialize,
    cache_control: &'static str,
) -> laravel::Result<Response> {
    let body = serde_json::to_vec(payload)?;
    let digest = Sha256::digest(&body);
    let etag = format!("\"{}\"", hex::encode(&digest[..16]));

    if etag_matches(request, &etag) {
        return Ok(StatusCode::NOT_MODIFIED.with_headers([("etag", etag.as_str()), ("cache-control", cache_control)]));
    }

    Ok(body.with_headers([
        ("content-type", "application/json"),
        ("etag", etag.as_str()),
        ("cache-control", cache_control),
    ]))
}

/// Weak ETag comparison per RFC 9110 so Cloudflare's `W/` prefix on compressed responses still matches.
fn etag_matches(request: &Request, etag: &str) -> bool {
    let target = strip_weak_prefix(etag);

    request.headers().get_all("if-none-match").iter().any(|value| {
        value.to_str().is_ok_and(|raw| {
            raw.split(',').any(|candidate| {
                let candidate = candidate.trim();
                candidate == "*" || strip_weak_prefix(candidate) == target
            })
        })
    })
}

fn strip_weak_prefix(tag: &str) -> &str {
    tag.strip_prefix("W/").or_else(|| tag.strip_prefix("w/")).unwrap_or(tag)
}
