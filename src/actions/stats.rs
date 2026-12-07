use laravel::cache;
use laravel::db;
use laravel::time::{Dates, Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatsRange {
    Days7,
    Days30,
    Days90,
    Days365,
    All,
}

impl StatsRange {
    pub fn parse(raw: Option<&str>) -> Self {
        match raw.unwrap_or("30d") {
            "7d" => Self::Days7,
            "30d" => Self::Days30,
            "90d" => Self::Days90,
            "365d" | "1y" => Self::Days365,
            "all" => Self::All,
            _ => Self::Days30,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Days7 => "7d",
            Self::Days30 => "30d",
            Self::Days90 => "90d",
            Self::Days365 => "365d",
            Self::All => "all",
        }
    }

    fn since(self) -> Option<Timestamp> {
        let now = laravel::now().timestamp();

        match self {
            Self::Days7 => Some(now.minus(7.days())),
            Self::Days30 => Some(now.minus(30.days())),
            Self::Days90 => Some(now.minus(90.days())),
            Self::Days365 => Some(now.minus(365.days())),
            Self::All => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, db::FromRow)]
pub struct RankedArtist {
    pub artist_name: String,
    pub plays: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, db::FromRow)]
pub struct RankedTrack {
    pub artist_name: String,
    pub track_name: String,
    pub release_name: Option<String>,
    pub artwork_url: Option<String>,
    pub plays: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, db::FromRow)]
pub struct RankedAlbum {
    pub artist_name: String,
    pub release_name: String,
    pub artwork_url: Option<String>,
    pub plays: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListeningStats {
    pub range: String,
    pub total_listens: i64,
    pub unique_artists: i64,
    pub unique_tracks: i64,
    pub total_listening_ms: i64,
    pub top_artists: Vec<RankedArtist>,
    pub top_tracks: Vec<RankedTrack>,
    pub top_albums: Vec<RankedAlbum>,
}

#[derive(Debug, Clone, Serialize, Deserialize, db::FromRow)]
pub struct ProfileSummary {
    pub total_listens: i64,
    pub first_listen_at: Option<Timestamp>,
}

#[derive(db::FromRow)]
struct TotalsRow {
    total_listens: i64,
    unique_artists: i64,
    unique_tracks: i64,
    total_listening_ms: i64,
}

pub async fn compute_stats_cached(user_id: i64, range: StatsRange, limit: i64) -> laravel::Result<ListeningStats> {
    let limit = limit.clamp(1, 50);
    let key = format!("stats:v1:{user_id}:{}:{limit}", range.as_str());

    cache::remember(&key, 45.seconds(), async || compute_stats(user_id, range, limit).await).await
}

/// All-time totals for a profile header, independent of the selected stats range.
pub async fn profile_summary_cached(user_id: i64) -> laravel::Result<ProfileSummary> {
    let key = format!("profile-summary:v1:{user_id}");

    cache::remember(&key, 45.seconds(), async || {
        let summary = db::query!(
            "SELECT COUNT(*) AS total_listens, MIN(played_at) AS first_listen_at
             FROM listens
             WHERE user_id = {user_id}"
        )
        .select_one_as::<ProfileSummary>()
        .await?;

        Ok(summary.unwrap_or(ProfileSummary {
            total_listens: 0,
            first_listen_at: None,
        }))
    })
    .await
}

pub async fn compute_stats(user_id: i64, range: StatsRange, limit: i64) -> laravel::Result<ListeningStats> {
    let limit = limit.clamp(1, 50);

    let (totals, top_artists, top_tracks, top_albums) = match range.since() {
        // The unary + keeps SQLite from picking a grouping index over the played_at range, which is far smaller
        // for a recent window than a pass over the user's whole history.
        Some(since) => {
            let totals = db::query!(
                "SELECT COUNT(*) AS total_listens,
                        COUNT(DISTINCT artist_name COLLATE NOCASE) AS unique_artists,
                        COUNT(DISTINCT lower(artist_name) || char(0) || lower(track_name)) AS unique_tracks,
                        COALESCE(SUM(duration_ms), 0) AS total_listening_ms
                 FROM listens
                 WHERE user_id = {user_id} AND played_at >= {since}"
            )
            .select_one_as::<TotalsRow>()
            .await?;

            let top_artists = db::query!(
                "WITH top AS (
                     SELECT artist_name, COUNT(*) AS plays
                     FROM listens
                     WHERE user_id = {user_id} AND played_at >= {since}
                     GROUP BY +artist_name COLLATE NOCASE
                     ORDER BY plays DESC, artist_name COLLATE NOCASE ASC
                     LIMIT {limit}
                 )
                 SELECT COALESCE(
                            (SELECT artist_name FROM listens INDEXED BY listens_user_id_artist_track_nocase_index
                             WHERE user_id = {user_id} AND artist_name = top.artist_name COLLATE NOCASE
                             GROUP BY +artist_name
                             ORDER BY COUNT(*) DESC, MAX(played_at) DESC
                             LIMIT 1),
                            top.artist_name
                        ) AS artist_name,
                        top.plays
                 FROM top
                 ORDER BY top.plays DESC, artist_name COLLATE NOCASE ASC"
            )
            .select_as::<RankedArtist>()
            .await?;

            let top_tracks = db::query!(
                "SELECT artist_name, track_name, MAX(release_name) AS release_name, MAX(artwork_url) AS artwork_url, COUNT(*) AS plays
                 FROM listens
                 WHERE user_id = {user_id} AND played_at >= {since}
                 GROUP BY +artist_name COLLATE NOCASE, +track_name COLLATE NOCASE
                 ORDER BY plays DESC, track_name COLLATE NOCASE ASC
                 LIMIT {limit}"
            )
            .select_as::<RankedTrack>()
            .await?;

            let top_albums = db::query!(
                "SELECT artist_name, release_name, MAX(artwork_url) AS artwork_url, COUNT(*) AS plays
                 FROM listens
                 WHERE user_id = {user_id} AND played_at >= {since} AND release_name IS NOT NULL AND release_name != ''
                 GROUP BY +artist_name COLLATE NOCASE, +release_name COLLATE NOCASE
                 ORDER BY plays DESC, release_name COLLATE NOCASE ASC
                 LIMIT {limit}"
            )
            .select_as::<RankedAlbum>()
            .await?;

            (totals, top_artists, top_tracks, top_albums)
        }
        // All-time charts rank from covering indexes first and only then look up a cover for the few winners;
        // grouping with MAX(artwork_url) directly would visit every row in the table.
        None => {
            let totals = db::query!(
                "SELECT (SELECT COUNT(*) FROM listens WHERE user_id = {user_id}) AS total_listens,
                        (SELECT COUNT(*) FROM (SELECT 1 FROM listens WHERE user_id = {user_id}
                                               GROUP BY artist_name COLLATE NOCASE))
                            AS unique_artists,
                        (SELECT COUNT(*) FROM (SELECT 1 FROM listens WHERE user_id = {user_id}
                                               GROUP BY artist_name COLLATE NOCASE, track_name COLLATE NOCASE))
                            AS unique_tracks,
                        (SELECT COALESCE(SUM(duration_ms), 0) FROM listens WHERE user_id = {user_id})
                            AS total_listening_ms"
            )
            .select_one_as::<TotalsRow>()
            .await?;

            let top_artists = db::query!(
                "WITH top AS (
                     SELECT artist_name, COUNT(*) AS plays
                     FROM listens
                     WHERE user_id = {user_id}
                     GROUP BY artist_name COLLATE NOCASE
                     ORDER BY plays DESC, artist_name COLLATE NOCASE ASC
                     LIMIT {limit}
                 )
                 SELECT COALESCE(
                            (SELECT artist_name FROM listens INDEXED BY listens_user_id_artist_track_nocase_index
                             WHERE user_id = {user_id} AND artist_name = top.artist_name COLLATE NOCASE
                             GROUP BY +artist_name
                             ORDER BY COUNT(*) DESC, MAX(played_at) DESC
                             LIMIT 1),
                            top.artist_name
                        ) AS artist_name,
                        top.plays
                 FROM top
                 ORDER BY top.plays DESC, artist_name COLLATE NOCASE ASC"
            )
            .select_as::<RankedArtist>()
            .await?;

            let top_tracks = db::query!(
                "WITH top AS (
                     SELECT artist_name, track_name, COUNT(*) AS plays
                     FROM listens
                     WHERE user_id = {user_id}
                     GROUP BY artist_name COLLATE NOCASE, track_name COLLATE NOCASE
                     ORDER BY plays DESC, track_name COLLATE NOCASE ASC
                     LIMIT {limit}
                 )
                 SELECT top.artist_name, top.track_name,
                        (SELECT MAX(release_name) FROM listens
                          WHERE user_id = {user_id} AND artist_name = top.artist_name COLLATE NOCASE
                            AND track_name = top.track_name COLLATE NOCASE) AS release_name,
                        (SELECT MAX(artwork_url) FROM listens
                          WHERE user_id = {user_id} AND artist_name = top.artist_name COLLATE NOCASE
                            AND track_name = top.track_name COLLATE NOCASE) AS artwork_url,
                        top.plays
                 FROM top
                 ORDER BY top.plays DESC, top.track_name COLLATE NOCASE ASC"
            )
            .select_as::<RankedTrack>()
            .await?;

            let top_albums = db::query!(
                "WITH top AS (
                     SELECT artist_name, release_name, COUNT(*) AS plays
                     FROM listens
                     WHERE user_id = {user_id} AND release_name IS NOT NULL AND release_name != ''
                     GROUP BY artist_name COLLATE NOCASE, release_name COLLATE NOCASE
                     ORDER BY plays DESC, release_name COLLATE NOCASE ASC
                     LIMIT {limit}
                 )
                 SELECT top.artist_name, top.release_name,
                        (SELECT MAX(artwork_url) FROM listens
                          WHERE user_id = {user_id} AND artist_name = top.artist_name COLLATE NOCASE
                            AND release_name = top.release_name COLLATE NOCASE) AS artwork_url,
                        top.plays
                 FROM top
                 ORDER BY top.plays DESC, top.release_name COLLATE NOCASE ASC"
            )
            .select_as::<RankedAlbum>()
            .await?;

            (totals, top_artists, top_tracks, top_albums)
        }
    };

    let totals = totals.unwrap_or(TotalsRow {
        total_listens: 0,
        unique_artists: 0,
        unique_tracks: 0,
        total_listening_ms: 0,
    });

    Ok(ListeningStats {
        range: range.as_str().to_owned(),
        total_listens: totals.total_listens,
        unique_artists: totals.unique_artists,
        unique_tracks: totals.unique_tracks,
        total_listening_ms: totals.total_listening_ms,
        top_artists,
        top_tracks,
        top_albums,
    })
}
