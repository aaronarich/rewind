use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::json;

use crate::actions::stats::{StatsRange, compute_stats_cached, profile_summary_cached};
use crate::models::{Listen, NowPlaying, User};

const RECENT_LISTENS: u64 = 10;
const TOP_CHART_SIZE: i64 = 10;
const TOP_ALBUMS_SIZE: usize = 8;

#[laravel::query]
pub struct ProfileQuery {
    pub range: Option<String>,
}

#[derive(Serialize)]
struct ProfileListen {
    id: i64,
    artist_name: String,
    track_name: String,
    release_name: Option<String>,
    duration_ms: Option<i64>,
    source: String,
    artwork_url: Option<String>,
    played_at: Timestamp,
}

impl From<Listen> for ProfileListen {
    fn from(listen: Listen) -> Self {
        Self {
            id: listen.id,
            artist_name: listen.artist_name,
            track_name: listen.track_name,
            release_name: listen.release_name,
            duration_ms: listen.duration_ms,
            source: listen.source,
            artwork_url: listen.artwork_url,
            played_at: listen.played_at,
        }
    }
}

#[derive(Serialize)]
struct ProfileNowPlaying {
    artist_name: String,
    track_name: String,
    release_name: Option<String>,
    duration_ms: Option<i64>,
    source: String,
    artwork_url: Option<String>,
    started_at: Timestamp,
    expires_at: Timestamp,
}

impl From<NowPlaying> for ProfileNowPlaying {
    fn from(track: NowPlaying) -> Self {
        Self {
            artist_name: track.artist_name,
            track_name: track.track_name,
            release_name: track.release_name,
            duration_ms: track.duration_ms,
            source: track.source,
            artwork_url: track.artwork_url,
            started_at: track.started_at,
            expires_at: track.expires_at,
        }
    }
}

pub async fn show(Params(username): Params<String>, Query(query): Query<ProfileQuery>) -> laravel::Result<Page> {
    let user = User::find_public(&username).await?;
    let range = StatsRange::parse(query.range.as_deref());

    let summary = profile_summary_cached(user.id).await?;
    let mut stats = compute_stats_cached(user.id, range, TOP_CHART_SIZE).await?;
    stats.top_albums.truncate(TOP_ALBUMS_SIZE);
    let now_playing = NowPlaying::active_for(user.id).await?.map(ProfileNowPlaying::from);
    let recent: Vec<ProfileListen> = Listen::query()
        .filter(Listen::user_id.eq(user.id))
        .order_by(Listen::played_at.desc())
        .order_by(Listen::id.desc())
        .limit(RECENT_LISTENS)
        .get()
        .await?
        .into_iter()
        .map(ProfileListen::from)
        .collect();

    Ok(inertia::render(
        "Profile",
        props! {
            profile => json!({
                "username": user.username,
                "name": user.name,
                "avatar_url": user.avatar_url().await?,
                "total_listens": summary.total_listens,
                "scrobbling_since": summary.first_listen_at,
            }),
            now_playing,
            stats,
            recent,
            range => range.as_str(),
        },
    ))
}
