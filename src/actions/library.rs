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

#[derive(db::FromRow)]
struct NameRow {
    name: String,
}

#[derive(Debug, Serialize)]
pub struct ArtistReport {
    #[serde(skip)]
    pub artist_name: String,
    #[serde(skip)]
    pub year: Option<i16>,
    pub summary: PlaySummary,
    pub tracks: Vec<TrackPlays>,
    pub albums: Vec<AlbumPlays>,
    pub years: Vec<YearPlays>,
    pub recent: Vec<PlayedListen>,
}

#[derive(Debug, Serialize)]
pub struct AlbumReport {
    #[serde(skip)]
    pub artist_name: String,
    #[serde(skip)]
    pub release_name: String,
    pub summary: PlaySummary,
    pub tracks: Vec<TrackPlays>,
    pub years: Vec<YearPlays>,
    pub recent: Vec<PlayedListen>,
}

#[derive(Debug, Serialize)]
pub struct TrackReport {
    #[serde(skip)]
    pub artist_name: String,
    #[serde(skip)]
    pub track_name: String,
    pub summary: PlaySummary,
    pub albums: Vec<AlbumPlays>,
    pub years: Vec<YearPlays>,
    pub recent: Vec<PlayedListen>,
}

/// Everything a user has played by one artist, optionally narrowed to a single calendar year, or `None` when they never have.
pub async fn artist_report(user_id: i64, artist: &str, year: Option<i16>) -> laravel::Result<Option<ArtistReport>> {
    let years = db::query!(
        "SELECT substr(played_at, 1, 4) AS year, COUNT(*) AS plays
         FROM listens INDEXED BY listens_user_id_artist_track_nocase_index
         WHERE user_id = {user_id} AND artist_name = {artist} COLLATE NOCASE
         GROUP BY year
         ORDER BY year ASC"
    )
    .select_as::<YearPlays>()
    .await?;
    if years.is_empty() {
        return Ok(None);
    }

    let selected_year = year.filter(|year| {
        let key = format!("{year:04}");
        years.iter().any(|entry| entry.year == key)
    });
    let year_filter = selected_year.map(|year| format!("{year:04}"));

    let artist_name = db::query!(
        "SELECT artist_name AS name
         FROM listens INDEXED BY listens_user_id_artist_track_nocase_index
         WHERE user_id = {user_id} AND artist_name = {artist} COLLATE NOCASE
         GROUP BY +artist_name
         ORDER BY COUNT(*) DESC, MAX(played_at) DESC
         LIMIT 1"
    )
    .select_one_as::<NameRow>()
    .await?
    .map_or_else(|| artist.to_owned(), |row| row.name);

    let summary = db::query!(
        "SELECT COUNT(*) AS plays,
                COUNT(DISTINCT track_name COLLATE NOCASE) AS tracks,
                COUNT(DISTINCT NULLIF(release_name, '') COLLATE NOCASE) AS albums,
                COALESCE(SUM(duration_ms), 0) AS listening_ms,
                NULL AS duration_ms,
                NULL AS artwork_url,
                MIN(played_at) AS first_played_at,
                MAX(played_at) AS last_played_at
         FROM listens INDEXED BY listens_user_id_artist_track_nocase_index
         WHERE user_id = {user_id}
           AND artist_name = {artist} COLLATE NOCASE
           AND ({year_filter} IS NULL OR substr(played_at, 1, 4) = {year_filter})"
    )
    .select_one_as::<PlaySummary>()
    .await?;
    let Some(summary) = summary.filter(|summary| summary.plays > 0) else {
        return Ok(None);
    };

    let tracks = db::query!(
        "SELECT track_name, MAX(release_name) AS release_name, MAX(artwork_url) AS artwork_url,
                MAX(duration_ms) AS duration_ms, COUNT(*) AS plays
         FROM listens INDEXED BY listens_user_id_artist_track_nocase_index
         WHERE user_id = {user_id}
           AND artist_name = {artist} COLLATE NOCASE
           AND ({year_filter} IS NULL OR substr(played_at, 1, 4) = {year_filter})
         GROUP BY track_name COLLATE NOCASE
         ORDER BY plays DESC, track_name COLLATE NOCASE ASC
         LIMIT {TRACK_LIMIT}"
    )
    .select_as::<TrackPlays>()
    .await?;

    let albums = db::query!(
        "SELECT {artist_name} AS artist_name, release_name, MAX(artwork_url) AS artwork_url, COUNT(*) AS plays
         FROM listens INDEXED BY listens_user_id_artist_track_nocase_index
         WHERE user_id = {user_id}
           AND artist_name = {artist} COLLATE NOCASE
           AND ({year_filter} IS NULL OR substr(played_at, 1, 4) = {year_filter})
           AND release_name IS NOT NULL AND release_name != ''
         GROUP BY release_name COLLATE NOCASE
         ORDER BY plays DESC, release_name COLLATE NOCASE ASC
         LIMIT {ALBUM_LIMIT}"
    )
    .select_as::<AlbumPlays>()
    .await?;

    let recent = db::query!(
        "SELECT id, artist_name, track_name, release_name, duration_ms, source, artwork_url, played_at
         FROM listens INDEXED BY listens_user_id_artist_track_nocase_index
         WHERE user_id = {user_id}
           AND artist_name = {artist} COLLATE NOCASE
           AND ({year_filter} IS NULL OR substr(played_at, 1, 4) = {year_filter})
         ORDER BY played_at DESC, id DESC
         LIMIT {RECENT_LIMIT}"
    )
    .select_as::<PlayedListen>()
    .await?;

    Ok(Some(ArtistReport {
        artist_name,
        year: selected_year,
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
                COUNT(DISTINCT track_name COLLATE NOCASE) AS tracks,
                1 AS albums,
                COALESCE(SUM(duration_ms), 0) AS listening_ms,
                NULL AS duration_ms,
                MAX(artwork_url) AS artwork_url,
                MIN(played_at) AS first_played_at,
                MAX(played_at) AS last_played_at
         FROM listens INDEXED BY listens_user_id_artist_release_nocase_index
         WHERE user_id = {user_id}
           AND artist_name = {artist} COLLATE NOCASE
           AND release_name = {release} COLLATE NOCASE"
    )
    .select_one_as::<PlaySummary>()
    .await?;
    let Some(summary) = summary.filter(|summary| summary.plays > 0) else {
        return Ok(None);
    };

    let artist_name = db::query!(
        "SELECT artist_name AS name
         FROM listens INDEXED BY listens_user_id_artist_release_nocase_index
         WHERE user_id = {user_id}
           AND artist_name = {artist} COLLATE NOCASE
           AND release_name = {release} COLLATE NOCASE
         GROUP BY +artist_name
         ORDER BY COUNT(*) DESC, MAX(played_at) DESC
         LIMIT 1"
    )
    .select_one_as::<NameRow>()
    .await?
    .map_or_else(|| artist.to_owned(), |row| row.name);

    let release_name = db::query!(
        "SELECT release_name AS name
         FROM listens INDEXED BY listens_user_id_artist_release_nocase_index
         WHERE user_id = {user_id}
           AND artist_name = {artist} COLLATE NOCASE
           AND release_name = {release} COLLATE NOCASE
         GROUP BY +release_name
         ORDER BY COUNT(*) DESC, MAX(played_at) DESC
         LIMIT 1"
    )
    .select_one_as::<NameRow>()
    .await?
    .map_or_else(|| release.to_owned(), |row| row.name);

    let tracks = db::query!(
        "SELECT track_name, MAX(release_name) AS release_name, MAX(artwork_url) AS artwork_url,
                MAX(duration_ms) AS duration_ms, COUNT(*) AS plays
         FROM listens INDEXED BY listens_user_id_artist_release_nocase_index
         WHERE user_id = {user_id}
           AND artist_name = {artist} COLLATE NOCASE
           AND release_name = {release} COLLATE NOCASE
         GROUP BY track_name COLLATE NOCASE
         ORDER BY plays DESC, track_name COLLATE NOCASE ASC
         LIMIT {TRACK_LIMIT}"
    )
    .select_as::<TrackPlays>()
    .await?;

    let years = db::query!(
        "SELECT substr(played_at, 1, 4) AS year, COUNT(*) AS plays
         FROM listens INDEXED BY listens_user_id_artist_release_nocase_index
         WHERE user_id = {user_id}
           AND artist_name = {artist} COLLATE NOCASE
           AND release_name = {release} COLLATE NOCASE
         GROUP BY year
         ORDER BY year ASC"
    )
    .select_as::<YearPlays>()
    .await?;

    let recent = db::query!(
        "SELECT id, artist_name, track_name, release_name, duration_ms, source, artwork_url, played_at
         FROM listens INDEXED BY listens_user_id_artist_release_nocase_index
         WHERE user_id = {user_id}
           AND artist_name = {artist} COLLATE NOCASE
           AND release_name = {release} COLLATE NOCASE
         ORDER BY played_at DESC, id DESC
         LIMIT {RECENT_LIMIT}"
    )
    .select_as::<PlayedListen>()
    .await?;

    Ok(Some(AlbumReport {
        artist_name,
        release_name,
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
                COUNT(DISTINCT NULLIF(release_name, '') COLLATE NOCASE) AS albums,
                COALESCE(SUM(duration_ms), 0) AS listening_ms,
                MAX(duration_ms) AS duration_ms,
                MAX(artwork_url) AS artwork_url,
                MIN(played_at) AS first_played_at,
                MAX(played_at) AS last_played_at
         FROM listens INDEXED BY listens_user_id_artist_track_nocase_index
         WHERE user_id = {user_id}
           AND artist_name = {artist} COLLATE NOCASE
           AND track_name = {track} COLLATE NOCASE"
    )
    .select_one_as::<PlaySummary>()
    .await?;
    let Some(summary) = summary.filter(|summary| summary.plays > 0) else {
        return Ok(None);
    };

    let artist_name = db::query!(
        "SELECT artist_name AS name
         FROM listens INDEXED BY listens_user_id_artist_track_nocase_index
         WHERE user_id = {user_id}
           AND artist_name = {artist} COLLATE NOCASE
           AND track_name = {track} COLLATE NOCASE
         GROUP BY +artist_name
         ORDER BY COUNT(*) DESC, MAX(played_at) DESC
         LIMIT 1"
    )
    .select_one_as::<NameRow>()
    .await?
    .map_or_else(|| artist.to_owned(), |row| row.name);

    let track_name = db::query!(
        "SELECT track_name AS name
         FROM listens INDEXED BY listens_user_id_artist_track_nocase_index
         WHERE user_id = {user_id}
           AND artist_name = {artist} COLLATE NOCASE
           AND track_name = {track} COLLATE NOCASE
         GROUP BY +track_name
         ORDER BY COUNT(*) DESC, MAX(played_at) DESC
         LIMIT 1"
    )
    .select_one_as::<NameRow>()
    .await?
    .map_or_else(|| track.to_owned(), |row| row.name);

    let albums = db::query!(
        "SELECT {artist_name} AS artist_name, release_name, MAX(artwork_url) AS artwork_url, COUNT(*) AS plays
         FROM listens INDEXED BY listens_user_id_artist_track_nocase_index
         WHERE user_id = {user_id}
           AND artist_name = {artist} COLLATE NOCASE
           AND track_name = {track} COLLATE NOCASE
           AND release_name IS NOT NULL AND release_name != ''
         GROUP BY release_name COLLATE NOCASE
         ORDER BY plays DESC, release_name COLLATE NOCASE ASC
         LIMIT {ALBUM_LIMIT}"
    )
    .select_as::<AlbumPlays>()
    .await?;

    let years = db::query!(
        "SELECT substr(played_at, 1, 4) AS year, COUNT(*) AS plays
         FROM listens INDEXED BY listens_user_id_artist_track_nocase_index
         WHERE user_id = {user_id}
           AND artist_name = {artist} COLLATE NOCASE
           AND track_name = {track} COLLATE NOCASE
         GROUP BY year
         ORDER BY year ASC"
    )
    .select_as::<YearPlays>()
    .await?;

    let recent = db::query!(
        "SELECT id, artist_name, track_name, release_name, duration_ms, source, artwork_url, played_at
         FROM listens INDEXED BY listens_user_id_artist_track_nocase_index
         WHERE user_id = {user_id}
           AND artist_name = {artist} COLLATE NOCASE
           AND track_name = {track} COLLATE NOCASE
         ORDER BY played_at DESC, id DESC
         LIMIT {TRACK_HISTORY_LIMIT}"
    )
    .select_as::<PlayedListen>()
    .await?;

    Ok(Some(TrackReport {
        artist_name,
        track_name,
        summary,
        albums,
        years,
        recent,
    }))
}
