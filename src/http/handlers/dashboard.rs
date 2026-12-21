use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::stats::{StatsRange, compute_stats_cached, profile_summary_cached};
use crate::models::{Listen, NowPlaying, SpotifyConnection, User};

const TOP_CHART_SIZE: i64 = 10;
const TOP_ALBUMS_SIZE: usize = 8;

#[laravel::query]
pub struct DashboardQuery {
    pub range: Option<String>,
}

#[laravel::auth::page(home)]
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<DashboardQuery>,
) -> laravel::Result<Page> {
    let range = StatsRange::parse(query.range.as_deref());

    let now_playing = NowPlaying::active_for(user.id).await?;
    let mut stats = compute_stats_cached(user.id, range, TOP_CHART_SIZE).await?;
    stats.top_albums.truncate(TOP_ALBUMS_SIZE);
    let recent = Listen::query()
        .filter(Listen::user_id.eq(user.id))
        .order_by(Listen::played_at.desc())
        .order_by(Listen::id.desc())
        .limit(10)
        .get()
        .await?;

    let spotify = SpotifyConnection::first_where(SpotifyConnection::user_id.eq(user.id)).await?;

    Ok(inertia::render(
        "Dashboard",
        props! {
            now_playing,
            stats,
            recent,
            range => range.as_str(),
            lifetime_listens => profile_summary_cached(user.id).await?.total_listens,
            spotify_connected => spotify.is_some(),
            spotify_last_synced_at => spotify.and_then(|conn| conn.last_synced_at),
        },
    ))
}
