use laravel::db;
use laravel::time::Timestamp;
use serde::Serialize;

const TRACK_LIMIT: i64 = 100;
const ALBUM_LIMIT: i64 = 100;
const RECENT_LIMIT: i64 = 10;
const TRACK_HISTORY_LIMIT: i64 = 50;

// Every query here names its index. Left alone, SQLite reads a user's whole history in `played_at` order to
// find the newest rows or group by year, which takes most of a second for an artist last played years ago.

/// Totals for one artist, album or track in a user's history. `tracks` and `albums` count distinct names.
#[derive(Debug, Serialize, db::FromRow)]
pub struct PlaySummary {
    pub plays: i64,
    pub tracks: i64,
    pub albums: i64,
    pub listening_ms: i64,
    pub duration_ms: Option<i64>,
    pub artwork_url: Option<String>,
    pub first_played_at: Option<Timestamp>,
    pub last_played_at: Option<Timestamp>,
}

#[derive(Debug, Serialize, db::FromRow)]
pub struct TrackPlays {
    pub track_name: String,
    pub release_name: Option<String>,
    pub artwork_url: Option<String>,
    pub duration_ms: Option<i64>,
    pub plays: i64,
}

#[derive(Debug, Serialize, db::FromRow)]
pub struct AlbumPlays {
    pub artist_name: String,
    pub release_name: String,
    pub artwork_url: Option<String>,
    pub plays: i64,
}

#[derive(Debug, Serialize, db::FromRow)]
pub struct YearPlays {
    pub year: String,
    pub plays: i64,
}

#[derive(Debug, Serialize, db::FromRow)]
pub struct PlayedListen {
    pub id: i64,
    pub artist_name: String,
    pub track_name: String,
    pub release_name: Option<String>,
    pub duration_ms: Option<i64>,
    pub source: String,
    pub artwork_url: Option<String>,
    pub played_at: Timestamp,
}

#[derive(Debug, Serialize)]
pub struct ArtistReport {
    pub summary: PlaySummary,
    pub tracks: Vec<TrackPlays>,
    pub albums: Vec<AlbumPlays>,
    pub years: Vec<YearPlays>,
    pub recent: Vec<PlayedListen>,
}

#[derive(Debug, Serialize)]
pub struct AlbumReport {
    pub summary: PlaySummary,
    pub tracks: Vec<TrackPlays>,
    pub years: Vec<YearPlays>,
    pub recent: Vec<PlayedListen>,
}

#[derive(Debug, Serialize)]
pub struct TrackReport {
    pub summary: PlaySummary,
    pub albums: Vec<AlbumPlays>,
    pub years: Vec<YearPlays>,
    pub recent: Vec<PlayedListen>,
}

/// Everything a user has played by one artist, or `None` when they never have.
pub async fn artist_report(user_id: i64, artist: &str) -> laravel::Result<Option<ArtistReport>> {
    let summary = db::query!(
        "SELECT COUNT(*) AS plays,
                COUNT(DISTINCT track_name) AS tracks,
                COUNT(DISTINCT NULLIF(release_name, '')) AS albums,
                COALESCE(SUM(duration_ms), 0) AS listening_ms,
                NULL AS duration_ms,
                NULL AS artwork_url,
                MIN(played_at) AS first_played_at,
                MAX(played_at) AS last_played_at
         FROM listens INDEXED BY listens_user_id_artist_name_track_name_index
         WHERE user_id = {user_id} AND artist_name = {artist}"
    )
    .select_one_as::<PlaySummary>()
    .await?;
    let Some(summary) = summary.filter(|summary| summary.plays > 0) else {
        return Ok(None);
    };

    let tracks = db::query!(
        "SELECT track_name, MAX(release_name) AS release_name, MAX(artwork_url) AS artwork_url,
                MAX(duration_ms) AS duration_ms, COUNT(*) AS plays
         FROM listens INDEXED BY listens_user_id_artist_name_track_name_index
         WHERE user_id = {user_id} AND artist_name = {artist}
         GROUP BY track_name
         ORDER BY plays DESC, track_name ASC
         LIMIT {TRACK_LIMIT}"
    )
    .select_as::<TrackPlays>()
    .await?;

    let albums = db::query!(
        "SELECT artist_name, release_name, MAX(artwork_url) AS artwork_url, COUNT(*) AS plays
         FROM listens INDEXED BY listens_user_id_artist_name_track_name_index
         WHERE user_id = {user_id} AND artist_name = {artist}
           AND release_name IS NOT NULL AND release_name != ''
         GROUP BY release_name
         ORDER BY plays DESC, release_name ASC
         LIMIT {ALBUM_LIMIT}"
    )
    .select_as::<AlbumPlays>()
    .await?;

    let years = db::query!(
        "SELECT substr(played_at, 1, 4) AS year, COUNT(*) AS plays
         FROM listens INDEXED BY listens_user_id_artist_name_track_name_index
         WHERE user_id = {user_id} AND artist_name = {artist}
         GROUP BY year
         ORDER BY year ASC"
    )
    .select_as::<YearPlays>()
    .await?;

    let recent = db::query!(
        "SELECT id, artist_name, track_name, release_name, duration_ms, source, artwork_url, played_at
         FROM listens INDEXED BY listens_user_id_artist_name_track_name_index
         WHERE user_id = {user_id} AND artist_name = {artist}
         ORDER BY played_at DESC, id DESC
         LIMIT {RECENT_LIMIT}"
    )
    .select_as::<PlayedListen>()
    .await?;

    Ok(Some(ArtistReport {
        summary,
        tracks,
        albums,
        years,
        recent,
    }))
}

/// Everything a user has played from one album, or `None` when they never have.
pub async fn album_report(user_id: i64, artist: &str, release: &str) -> laravel::Result<Option<AlbumReport>> {
    let summary = db::query!(
        "SELECT COUNT(*) AS plays,
                COUNT(DISTINCT track_name) AS tracks,
                1 AS albums,
                COALESCE(SUM(duration_ms), 0) AS listening_ms,
                NULL AS duration_ms,
                MAX(artwork_url) AS artwork_url,
                MIN(played_at) AS first_played_at,
                MAX(played_at) AS last_played_at
         FROM listens INDEXED BY listens_user_id_artist_name_release_name_index
         WHERE user_id = {user_id} AND artist_name = {artist} AND release_name = {release}"
    )
    .select_one_as::<PlaySummary>()
    .await?;
    let Some(summary) = summary.filter(|summary| summary.plays > 0) else {
        return Ok(None);
    };

    let tracks = db::query!(
        "SELECT track_name, MAX(release_name) AS release_name, MAX(artwork_url) AS artwork_url,
                MAX(duration_ms) AS duration_ms, COUNT(*) AS plays
         FROM listens INDEXED BY listens_user_id_artist_name_release_name_index
         WHERE user_id = {user_id} AND artist_name = {artist} AND release_name = {release}
         GROUP BY track_name
         ORDER BY plays DESC, track_name ASC
         LIMIT {TRACK_LIMIT}"
    )
    .select_as::<TrackPlays>()
    .await?;

    let years = db::query!(
        "SELECT substr(played_at, 1, 4) AS year, COUNT(*) AS plays
         FROM listens INDEXED BY listens_user_id_artist_name_release_name_index
         WHERE user_id = {user_id} AND artist_name = {artist} AND release_name = {release}
         GROUP BY year
         ORDER BY year ASC"
    )
    .select_as::<YearPlays>()
    .await?;

    let recent = db::query!(
        "SELECT id, artist_name, track_name, release_name, duration_ms, source, artwork_url, played_at
         FROM listens INDEXED BY listens_user_id_artist_name_release_name_index
         WHERE user_id = {user_id} AND artist_name = {artist} AND release_name = {release}
         ORDER BY played_at DESC, id DESC
         LIMIT {RECENT_LIMIT}"
    )
    .select_as::<PlayedListen>()
    .await?;

    Ok(Some(AlbumReport {
        summary,
        tracks,
        years,
        recent,
    }))
}

/// Every play of one track by a user, or `None` when they never played it.
pub async fn track_report(user_id: i64, artist: &str, track: &str) -> laravel::Result<Option<TrackReport>> {
    let summary = db::query!(
        "SELECT COUNT(*) AS plays,
                1 AS tracks,
                COUNT(DISTINCT NULLIF(release_name, '')) AS albums,
                COALESCE(SUM(duration_ms), 0) AS listening_ms,
                MAX(duration_ms) AS duration_ms,
                MAX(artwork_url) AS artwork_url,
                MIN(played_at) AS first_played_at,
                MAX(played_at) AS last_played_at
         FROM listens INDEXED BY listens_user_id_artist_name_track_name_index
         WHERE user_id = {user_id} AND artist_name = {artist} AND track_name = {track}"
    )
    .select_one_as::<PlaySummary>()
    .await?;
    let Some(summary) = summary.filter(|summary| summary.plays > 0) else {
        return Ok(None);
    };

    let albums = db::query!(
        "SELECT artist_name, release_name, MAX(artwork_url) AS artwork_url, COUNT(*) AS plays
         FROM listens INDEXED BY listens_user_id_artist_name_track_name_index
         WHERE user_id = {user_id} AND artist_name = {artist} AND track_name = {track}
           AND release_name IS NOT NULL AND release_name != ''
         GROUP BY release_name
         ORDER BY plays DESC, release_name ASC
         LIMIT {ALBUM_LIMIT}"
    )
    .select_as::<AlbumPlays>()
    .await?;

    let years = db::query!(
        "SELECT substr(played_at, 1, 4) AS year, COUNT(*) AS plays
         FROM listens INDEXED BY listens_user_id_artist_name_track_name_index
         WHERE user_id = {user_id} AND artist_name = {artist} AND track_name = {track}
         GROUP BY year
         ORDER BY year ASC"
    )
    .select_as::<YearPlays>()
    .await?;

    let recent = db::query!(
        "SELECT id, artist_name, track_name, release_name, duration_ms, source, artwork_url, played_at
         FROM listens INDEXED BY listens_user_id_artist_name_track_name_index
         WHERE user_id = {user_id} AND artist_name = {artist} AND track_name = {track}
         ORDER BY played_at DESC, id DESC
         LIMIT {TRACK_HISTORY_LIMIT}"
    )
    .select_as::<PlayedListen>()
    .await?;

    Ok(Some(TrackReport {
        summary,
        albums,
        years,
        recent,
    }))
}
