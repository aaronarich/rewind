use std::collections::HashSet;

use laravel::db;
use laravel::model::update;
use laravel::time::{Dates, Timestamp, ToSpan, civil};
use serde::{Deserialize, Serialize};

use crate::actions::stats::RankedArtist;
use crate::config::services::Spotify;
use crate::models::{NowPlaying, SpotifyConnection, User};
use crate::services::spotify::{self, SpotifyError, SpotifyPlaylist, SpotifyTrack};

#[derive(Debug)]
pub enum McpActionError {
    User(String),
    Internal(laravel::Error),
}

impl From<laravel::Error> for McpActionError {
    fn from(error: laravel::Error) -> Self {
        Self::Internal(error)
    }
}

impl From<SpotifyError> for McpActionError {
    fn from(error: SpotifyError) -> Self {
        Self::User(error.to_string())
    }
}

#[derive(Debug, Serialize, db::FromRow)]
pub struct YearOverview {
    pub year: String,
    pub plays: i64,
    pub unique_artists: i64,
    pub unique_tracks: i64,
}

#[derive(Debug, Serialize)]
pub struct NowPlayingSummary {
    pub artist_name: String,
    pub track_name: String,
    pub release_name: Option<String>,
    pub source: String,
    pub started_at: Timestamp,
    pub expires_at: Timestamp,
}

#[derive(Debug, Serialize)]
pub struct SpotifyConnectionSummary {
    pub configured: bool,
    pub connected: bool,
    pub display_name: Option<String>,
    pub needs_reauth: bool,
    pub has_playlist_scopes: bool,
}

#[derive(Debug, Serialize)]
pub struct ListeningOverview {
    pub username: String,
    pub total_listens: i64,
    pub unique_artists: i64,
    pub unique_tracks: i64,
    pub total_listening_ms: i64,
    pub total_listening_hours: f64,
    pub first_listen_at: Option<Timestamp>,
    pub last_listen_at: Option<Timestamp>,
    pub years: Vec<YearOverview>,
    pub now_playing: Option<NowPlayingSummary>,
    pub spotify: SpotifyConnectionSummary,
}

#[derive(Debug, Default, Deserialize)]
pub struct StatsFilter {
    pub range: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub year: Option<i16>,
    pub month: Option<i8>,
    #[serde(default)]
    pub group_by_year: bool,
    pub limit: Option<i64>,
}

#[derive(Debug, Serialize, db::FromRow)]
pub struct McpRankedTrack {
    pub artist_name: String,
    pub track_name: String,
    pub release_name: Option<String>,
    pub plays: i64,
    pub spotify_track_id: Option<String>,
}

#[derive(Debug, Serialize, db::FromRow)]
pub struct McpRankedAlbum {
    pub artist_name: String,
    pub release_name: String,
    pub plays: i64,
}

#[derive(Debug, Serialize)]
pub struct YearBreakdownStats {
    pub year: String,
    pub total_listens: i64,
    pub unique_artists: i64,
    pub unique_tracks: i64,
    pub top_artists: Vec<RankedArtist>,
    pub top_tracks: Vec<McpRankedTrack>,
    pub top_albums: Vec<McpRankedAlbum>,
}

#[derive(Debug, Serialize)]
pub struct McpListeningStats {
    pub period_description: String,
    pub total_listens: i64,
    pub unique_artists: i64,
    pub unique_tracks: i64,
    pub total_listening_ms: i64,
    pub top_artists: Vec<RankedArtist>,
    pub top_tracks: Vec<McpRankedTrack>,
    pub top_albums: Vec<McpRankedAlbum>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by_year: Option<Vec<YearBreakdownStats>>,
}

#[derive(Debug, Default, Deserialize)]
pub struct SearchListensFilter {
    pub query: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub source: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub year: Option<i16>,
    pub month: Option<i8>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Serialize, db::FromRow)]
pub struct McpListenItem {
    pub id: i64,
    pub artist_name: String,
    pub track_name: String,
    pub release_name: Option<String>,
    pub duration_ms: Option<i64>,
    pub source: String,
    pub spotify_track_id: Option<String>,
    pub played_at: Timestamp,
}

#[derive(Debug, Serialize)]
pub struct SearchListensResult {
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
    pub has_more: bool,
    pub listens: Vec<McpListenItem>,
}

#[derive(Debug, Serialize)]
pub struct NowPlayingOverview {
    pub now_playing: Option<NowPlayingSummary>,
    pub recent: Vec<McpListenItem>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PlaylistTrackInput {
    pub spotify_uri: Option<String>,
    pub spotify_id: Option<String>,
    pub artist: Option<String>,
    pub track: Option<String>,
    pub album: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePlaylistInput {
    pub name: String,
    pub description: Option<String>,
    #[serde(default)]
    pub public: bool,
    #[serde(default)]
    pub tracks: Vec<PlaylistTrackInput>,
}

#[derive(Debug, Serialize)]
pub struct ResolvedTrackSummary {
    pub artist: String,
    pub track: String,
    pub spotify_uri: String,
    pub matched_via: &'static str,
}

#[derive(Debug, Serialize)]
pub struct UnmatchedTrackSummary {
    pub artist: Option<String>,
    pub track: Option<String>,
    pub reason: String,
}

#[derive(Debug, Serialize)]
pub struct CreatedPlaylistResult {
    pub playlist_id: String,
    pub name: String,
    pub description: Option<String>,
    pub public: bool,
    pub url: Option<String>,
    pub uri: String,
    pub requested_count: usize,
    pub added_count: usize,
    pub added_tracks: Vec<ResolvedTrackSummary>,
    pub unmatched_tracks: Vec<UnmatchedTrackSummary>,
}

#[derive(Debug, Serialize)]
pub struct AddedTracksResult {
    pub playlist_id: String,
    pub requested_count: usize,
    pub added_count: usize,
    pub added_tracks: Vec<ResolvedTrackSummary>,
    pub unmatched_tracks: Vec<UnmatchedTrackSummary>,
}

#[derive(Debug, Serialize)]
pub struct SpotifyPlaylistSummary {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub public: Option<bool>,
    pub url: Option<String>,
    pub uri: String,
    pub track_count: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct SpotifyTrackResult {
    pub spotify_id: String,
    pub spotify_uri: String,
    pub artist: String,
    pub track: String,
    pub album: Option<String>,
    pub duration_ms: Option<i64>,
    pub isrc: Option<String>,
}

#[derive(db::FromRow)]
struct OverviewTotalsRow {
    total_listens: i64,
    unique_artists: i64,
    unique_tracks: i64,
    total_listening_ms: i64,
    first_listen_at: Option<Timestamp>,
    last_listen_at: Option<Timestamp>,
}

#[derive(db::FromRow)]
struct PeriodTotalsRow {
    total_listens: i64,
    unique_artists: i64,
    unique_tracks: i64,
    total_listening_ms: i64,
}

#[derive(db::FromRow)]
struct YearCountRow {
    year: String,
    total_listens: i64,
    unique_artists: i64,
    unique_tracks: i64,
}

#[derive(db::FromRow)]
struct CountRow {
    total: i64,
}

#[derive(db::FromRow)]
struct StoredTrackIds {
    external_id: Option<String>,
    isrc: Option<String>,
}

struct ResolvedPeriod {
    from: Option<Timestamp>,
    to: Option<Timestamp>,
    month_str: Option<String>,
    description: String,
}

pub async fn listening_overview(user: &User, spotify_config: &Spotify) -> laravel::Result<ListeningOverview> {
    let user_id = user.id;

    let totals = db::query!(
        "SELECT COUNT(*) AS total_listens,
                COUNT(DISTINCT artist_name COLLATE NOCASE) AS unique_artists,
                COUNT(DISTINCT lower(artist_name) || char(0) || lower(track_name)) AS unique_tracks,
                COALESCE(SUM(duration_ms), 0) AS total_listening_ms,
                MIN(played_at) AS first_listen_at,
                MAX(played_at) AS last_listen_at
         FROM listens
         WHERE user_id = {user_id}"
    )
    .select_one_as::<OverviewTotalsRow>()
    .await?
    .unwrap_or(OverviewTotalsRow {
        total_listens: 0,
        unique_artists: 0,
        unique_tracks: 0,
        total_listening_ms: 0,
        first_listen_at: None,
        last_listen_at: None,
    });

    let years = db::query!(
        "SELECT substr(played_at, 1, 4) AS year,
                COUNT(*) AS plays,
                COUNT(DISTINCT artist_name COLLATE NOCASE) AS unique_artists,
                COUNT(DISTINCT lower(artist_name) || char(0) || lower(track_name)) AS unique_tracks
         FROM listens
         WHERE user_id = {user_id}
         GROUP BY year
         ORDER BY year ASC"
    )
    .select_as::<YearOverview>()
    .await?;

    let now_playing = NowPlaying::active_for(user_id).await?.map(now_playing_summary);
    let connection = SpotifyConnection::first_where(SpotifyConnection::user_id.eq(user_id)).await?;

    let spotify = SpotifyConnectionSummary {
        configured: spotify_config.is_configured(),
        connected: connection.is_some(),
        display_name: connection.as_ref().and_then(|c| c.display_name.clone()),
        needs_reauth: connection.as_ref().is_some_and(|c| c.needs_reauth),
        has_playlist_scopes: connection.as_ref().is_some_and(SpotifyConnection::has_playlist_scopes),
    };

    let hours = (totals.total_listening_ms as f64 / 3_600_000.0 * 10.0).round() / 10.0;

    Ok(ListeningOverview {
        username: user.username.clone(),
        total_listens: totals.total_listens,
        unique_artists: totals.unique_artists,
        unique_tracks: totals.unique_tracks,
        total_listening_ms: totals.total_listening_ms,
        total_listening_hours: hours,
        first_listen_at: totals.first_listen_at,
        last_listen_at: totals.last_listen_at,
        years,
        now_playing,
        spotify,
    })
}

pub async fn listening_stats(user_id: i64, filters: StatsFilter) -> Result<McpListeningStats, McpActionError> {
    let limit = filters.limit.unwrap_or(15).clamp(1, 50);
    let period = resolve_period(
        filters.range.as_deref(),
        filters.from.as_deref(),
        filters.to.as_deref(),
        filters.year,
        filters.month,
    )?;

    let from = period.from;
    let to = period.to;
    let month_str = period.month_str.clone();

    let totals = db::query!(
        "SELECT COUNT(*) AS total_listens,
                COUNT(DISTINCT artist_name COLLATE NOCASE) AS unique_artists,
                COUNT(DISTINCT lower(artist_name) || char(0) || lower(track_name)) AS unique_tracks,
                COALESCE(SUM(duration_ms), 0) AS total_listening_ms
         FROM listens
         WHERE user_id = {user_id}
           AND ({from} IS NULL OR played_at >= {from})
           AND ({to} IS NULL OR played_at < {to})
           AND ({month_str} IS NULL OR substr(played_at, 6, 2) = {month_str})"
    )
    .select_one_as::<PeriodTotalsRow>()
    .await?
    .unwrap_or(PeriodTotalsRow {
        total_listens: 0,
        unique_artists: 0,
        unique_tracks: 0,
        total_listening_ms: 0,
    });

    let top_artists = query_top_artists(user_id, from, to, month_str.as_deref(), None, limit).await?;
    let top_tracks = query_top_tracks(user_id, from, to, month_str.as_deref(), None, limit).await?;
    let top_albums = query_top_albums(user_id, from, to, month_str.as_deref(), None, limit).await?;

    let by_year = if filters.group_by_year {
        let year_rows = db::query!(
            "SELECT substr(played_at, 1, 4) AS year,
                    COUNT(*) AS total_listens,
                    COUNT(DISTINCT artist_name COLLATE NOCASE) AS unique_artists,
                    COUNT(DISTINCT lower(artist_name) || char(0) || lower(track_name)) AS unique_tracks
             FROM listens
             WHERE user_id = {user_id}
               AND ({from} IS NULL OR played_at >= {from})
               AND ({to} IS NULL OR played_at < {to})
               AND ({month_str} IS NULL OR substr(played_at, 6, 2) = {month_str})
             GROUP BY year
             ORDER BY year ASC"
        )
        .select_as::<YearCountRow>()
        .await?;

        let per_year_limit = limit.min(20);
        let mut breakdowns = Vec::with_capacity(year_rows.len());

        for row in year_rows {
            let year_artists =
                query_top_artists(user_id, from, to, month_str.as_deref(), Some(&row.year), per_year_limit).await?;
            let year_tracks =
                query_top_tracks(user_id, from, to, month_str.as_deref(), Some(&row.year), per_year_limit).await?;
            let year_albums =
                query_top_albums(user_id, from, to, month_str.as_deref(), Some(&row.year), per_year_limit).await?;

            breakdowns.push(YearBreakdownStats {
                year: row.year,
                total_listens: row.total_listens,
                unique_artists: row.unique_artists,
                unique_tracks: row.unique_tracks,
                top_artists: year_artists,
                top_tracks: year_tracks,
                top_albums: year_albums,
            });
        }

        Some(breakdowns)
    } else {
        None
    };

    Ok(McpListeningStats {
        period_description: period.description,
        total_listens: totals.total_listens,
        unique_artists: totals.unique_artists,
        unique_tracks: totals.unique_tracks,
        total_listening_ms: totals.total_listening_ms,
        top_artists,
        top_tracks,
        top_albums,
        by_year,
    })
}

pub async fn search_listens(user_id: i64, filters: SearchListensFilter) -> Result<SearchListensResult, McpActionError> {
    let limit = filters.limit.unwrap_or(25).clamp(1, 100);
    let offset = filters.offset.unwrap_or(0).max(0);

    let period = resolve_period(
        None,
        filters.from.as_deref(),
        filters.to.as_deref(),
        filters.year,
        filters.month,
    )?;

    let query_pat = like_pattern(filters.query.as_deref());
    let artist_pat = like_pattern(filters.artist.as_deref());
    let album_pat = like_pattern(filters.album.as_deref());
    let source = filters
        .source
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);

    let from = period.from;
    let to = period.to;
    let month_str = period.month_str;

    let total = db::query!(
        "SELECT COUNT(*) AS total
         FROM listens
         WHERE user_id = {user_id}
           AND ({from} IS NULL OR played_at >= {from})
           AND ({to} IS NULL OR played_at < {to})
           AND ({month_str} IS NULL OR substr(played_at, 6, 2) = {month_str})
           AND ({source} IS NULL OR lower(source) = {source})
           AND ({artist_pat} IS NULL OR artist_name LIKE {artist_pat} ESCAPE '!')
           AND ({album_pat} IS NULL OR release_name LIKE {album_pat} ESCAPE '!')
           AND ({query_pat} IS NULL
                OR artist_name LIKE {query_pat} ESCAPE '!'
                OR track_name LIKE {query_pat} ESCAPE '!'
                OR release_name LIKE {query_pat} ESCAPE '!')"
    )
    .select_one_as::<CountRow>()
    .await?
    .map_or(0, |row| row.total);

    let listens = db::query!(
        "SELECT id, artist_name, track_name, release_name, duration_ms, source,
                CASE WHEN source LIKE 'spotify%' AND external_id IS NOT NULL AND external_id != ''
                     THEN external_id ELSE NULL END AS spotify_track_id,
                played_at
         FROM listens
         WHERE user_id = {user_id}
           AND ({from} IS NULL OR played_at >= {from})
           AND ({to} IS NULL OR played_at < {to})
           AND ({month_str} IS NULL OR substr(played_at, 6, 2) = {month_str})
           AND ({source} IS NULL OR lower(source) = {source})
           AND ({artist_pat} IS NULL OR artist_name LIKE {artist_pat} ESCAPE '!')
           AND ({album_pat} IS NULL OR release_name LIKE {album_pat} ESCAPE '!')
           AND ({query_pat} IS NULL
                OR artist_name LIKE {query_pat} ESCAPE '!'
                OR track_name LIKE {query_pat} ESCAPE '!'
                OR release_name LIKE {query_pat} ESCAPE '!')
         ORDER BY played_at DESC, id DESC
         LIMIT {limit} OFFSET {offset}"
    )
    .select_as::<McpListenItem>()
    .await?;

    let has_more = offset + (listens.len() as i64) < total;

    Ok(SearchListensResult {
        total,
        limit,
        offset,
        has_more,
        listens,
    })
}

pub async fn now_playing_and_recent(user_id: i64, recent_limit: i64) -> laravel::Result<NowPlayingOverview> {
    let limit = recent_limit.clamp(1, 50);
    let now_playing = NowPlaying::active_for(user_id).await?.map(now_playing_summary);

    let recent = db::query!(
        "SELECT id, artist_name, track_name, release_name, duration_ms, source,
                CASE WHEN source LIKE 'spotify%' AND external_id IS NOT NULL AND external_id != ''
                     THEN external_id ELSE NULL END AS spotify_track_id,
                played_at
         FROM listens
         WHERE user_id = {user_id}
         ORDER BY played_at DESC, id DESC
         LIMIT {limit}"
    )
    .select_as::<McpListenItem>()
    .await?;

    Ok(NowPlayingOverview { now_playing, recent })
}

pub async fn search_spotify_tracks(
    user_id: i64,
    config: &Spotify,
    query: &str,
    limit: usize,
) -> Result<Vec<SpotifyTrackResult>, McpActionError> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err(McpActionError::User("Search query must not be empty.".to_owned()));
    }

    if !config.is_configured() {
        return Err(McpActionError::User(
            "Spotify credentials are not configured on this Rewind server.".to_owned(),
        ));
    }

    let tracks = if let Some(mut connection) = SpotifyConnection::first_where(SpotifyConnection::user_id.eq(user_id))
        .await?
        .filter(|c| !c.needs_reauth)
    {
        run_with_fresh_token(&mut connection, config, |token| {
            let query = trimmed.to_owned();
            async move { spotify::search_tracks(&token, &query, limit).await }
        })
        .await?
    } else {
        let token = spotify::client_credentials_token(config).await?;
        spotify::search_tracks(&token.access_token, trimmed, limit).await?
    };

    Ok(tracks.into_iter().filter_map(track_to_result).collect())
}

pub async fn list_spotify_playlists(
    user_id: i64,
    config: &Spotify,
    limit: usize,
) -> Result<Vec<SpotifyPlaylistSummary>, McpActionError> {
    let mut connection = require_spotify_connection(user_id, config).await?;

    let playlists = run_with_fresh_token(&mut connection, config, |token| async move {
        spotify::user_playlists(&token, limit).await
    })
    .await?;

    Ok(playlists.into_iter().map(playlist_to_summary).collect())
}

pub async fn create_spotify_playlist(
    user_id: i64,
    config: &Spotify,
    input: CreatePlaylistInput,
) -> Result<CreatedPlaylistResult, McpActionError> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(McpActionError::User("Playlist name must not be empty.".to_owned()));
    }
    if name.chars().count() > 100 {
        return Err(McpActionError::User(
            "Playlist name must be 100 characters or fewer.".to_owned(),
        ));
    }

    let description = input
        .description
        .as_deref()
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .map(|d| d.chars().take(300).collect::<String>());

    let mut connection = require_spotify_connection(user_id, config).await?;

    let spotify_user_id = match connection.spotify_user_id.clone().filter(|id| !id.is_empty()) {
        Some(id) => id,
        None => {
            let profile = run_with_fresh_token(&mut connection, config, |token| async move {
                spotify::current_user_profile(&token).await
            })
            .await?;
            let id = profile.id.clone();
            let _ = update!(connection {
                spotify_user_id: Some(id.clone()),
            })
            .await;
            id
        }
    };

    let requested_count = input.tracks.len();
    let (added_tracks, unmatched_tracks) = resolve_tracks(user_id, &mut connection, config, input.tracks).await?;

    let name_owned = name.to_owned();
    let desc_owned = description.clone();
    let public = input.public;
    let playlist = run_with_fresh_token(&mut connection, config, |token| {
        let user_id = spotify_user_id.clone();
        let name = name_owned.clone();
        let desc = desc_owned.clone();
        async move { spotify::create_playlist(&token, &user_id, &name, desc.as_deref(), public).await }
    })
    .await?;

    let uris: Vec<String> = added_tracks.iter().map(|t| t.spotify_uri.clone()).collect();
    if !uris.is_empty() {
        let playlist_id = playlist.id.clone();
        run_with_fresh_token(&mut connection, config, |token| {
            let playlist_id = playlist_id.clone();
            let uris = uris.clone();
            async move { spotify::add_tracks_to_playlist(&token, &playlist_id, &uris).await }
        })
        .await?;
    }

    Ok(CreatedPlaylistResult {
        url: playlist.spotify_url().map(ToOwned::to_owned),
        playlist_id: playlist.id,
        name: playlist.name,
        description: playlist.description.or(description),
        public: playlist.public.unwrap_or(public),
        uri: playlist.uri,
        requested_count,
        added_count: added_tracks.len(),
        added_tracks,
        unmatched_tracks,
    })
}

pub async fn add_tracks_to_spotify_playlist(
    user_id: i64,
    config: &Spotify,
    playlist_id: &str,
    tracks: Vec<PlaylistTrackInput>,
) -> Result<AddedTracksResult, McpActionError> {
    let playlist_id = playlist_id.trim();
    if playlist_id.is_empty() {
        return Err(McpActionError::User("playlist_id must not be empty.".to_owned()));
    }
    if tracks.is_empty() {
        return Err(McpActionError::User("Provide at least one track to add.".to_owned()));
    }

    let mut connection = require_spotify_connection(user_id, config).await?;
    let requested_count = tracks.len();
    let (added_tracks, unmatched_tracks) = resolve_tracks(user_id, &mut connection, config, tracks).await?;

    let uris: Vec<String> = added_tracks.iter().map(|t| t.spotify_uri.clone()).collect();
    if !uris.is_empty() {
        let id = playlist_id.to_owned();
        run_with_fresh_token(&mut connection, config, |token| {
            let id = id.clone();
            let uris = uris.clone();
            async move { spotify::add_tracks_to_playlist(&token, &id, &uris).await }
        })
        .await?;
    }

    Ok(AddedTracksResult {
        playlist_id: playlist_id.to_owned(),
        requested_count,
        added_count: added_tracks.len(),
        added_tracks,
        unmatched_tracks,
    })
}

async fn query_top_artists(
    user_id: i64,
    from: Option<Timestamp>,
    to: Option<Timestamp>,
    month_str: Option<&str>,
    year_str: Option<&str>,
    limit: i64,
) -> laravel::Result<Vec<RankedArtist>> {
    db::query!(
        "SELECT artist_name, COUNT(*) AS plays
         FROM listens
         WHERE user_id = {user_id}
           AND ({from} IS NULL OR played_at >= {from})
           AND ({to} IS NULL OR played_at < {to})
           AND ({month_str} IS NULL OR substr(played_at, 6, 2) = {month_str})
           AND ({year_str} IS NULL OR substr(played_at, 1, 4) = {year_str})
         GROUP BY +artist_name COLLATE NOCASE
         ORDER BY plays DESC, artist_name COLLATE NOCASE ASC
         LIMIT {limit}"
    )
    .select_as::<RankedArtist>()
    .await
}

async fn query_top_tracks(
    user_id: i64,
    from: Option<Timestamp>,
    to: Option<Timestamp>,
    month_str: Option<&str>,
    year_str: Option<&str>,
    limit: i64,
) -> laravel::Result<Vec<McpRankedTrack>> {
    db::query!(
        "SELECT artist_name,
                track_name,
                MAX(release_name) AS release_name,
                COUNT(*) AS plays,
                MAX(CASE WHEN source LIKE 'spotify%' AND external_id IS NOT NULL AND external_id != ''
                         THEN external_id ELSE NULL END) AS spotify_track_id
         FROM listens
         WHERE user_id = {user_id}
           AND ({from} IS NULL OR played_at >= {from})
           AND ({to} IS NULL OR played_at < {to})
           AND ({month_str} IS NULL OR substr(played_at, 6, 2) = {month_str})
           AND ({year_str} IS NULL OR substr(played_at, 1, 4) = {year_str})
         GROUP BY +artist_name COLLATE NOCASE, +track_name COLLATE NOCASE
         ORDER BY plays DESC, track_name COLLATE NOCASE ASC
         LIMIT {limit}"
    )
    .select_as::<McpRankedTrack>()
    .await
}

async fn query_top_albums(
    user_id: i64,
    from: Option<Timestamp>,
    to: Option<Timestamp>,
    month_str: Option<&str>,
    year_str: Option<&str>,
    limit: i64,
) -> laravel::Result<Vec<McpRankedAlbum>> {
    db::query!(
        "SELECT artist_name, release_name, COUNT(*) AS plays
         FROM listens
         WHERE user_id = {user_id}
           AND release_name IS NOT NULL AND release_name != ''
           AND ({from} IS NULL OR played_at >= {from})
           AND ({to} IS NULL OR played_at < {to})
           AND ({month_str} IS NULL OR substr(played_at, 6, 2) = {month_str})
           AND ({year_str} IS NULL OR substr(played_at, 1, 4) = {year_str})
         GROUP BY +artist_name COLLATE NOCASE, +release_name COLLATE NOCASE
         ORDER BY plays DESC, release_name COLLATE NOCASE ASC
         LIMIT {limit}"
    )
    .select_as::<McpRankedAlbum>()
    .await
}

fn resolve_period(
    range: Option<&str>,
    from: Option<&str>,
    to: Option<&str>,
    year: Option<i16>,
    month: Option<i8>,
) -> Result<ResolvedPeriod, McpActionError> {
    if let Some(m) = month
        && !(1..=12).contains(&m)
    {
        return Err(McpActionError::User(format!(
            "Invalid month {m}: expected a number between 1 and 12."
        )));
    }

    if let Some(y) = year {
        let start_month = month.unwrap_or(1);
        let start = civil::Date::new(y, start_month, 1)
            .map_err(|_| McpActionError::User(format!("Invalid year/month: {y}-{start_month:02}.")))?;
        let length = if month.is_some() { 1.month() } else { 1.year() };
        let end = start
            .checked_add(length)
            .map_err(|_| McpActionError::User("Date range overflow.".to_owned()))?;

        let start_ts = start
            .in_tz("UTC")
            .map_err(|_| McpActionError::User("Invalid start date.".to_owned()))?
            .timestamp();
        let end_ts = end
            .in_tz("UTC")
            .map_err(|_| McpActionError::User("Invalid end date.".to_owned()))?
            .timestamp();

        let description = match month {
            Some(m) => format!("{} {y}", month_name(m)),
            None => format!("Year {y}"),
        };

        return Ok(ResolvedPeriod {
            from: Some(start_ts),
            to: Some(end_ts),
            month_str: None,
            description,
        });
    }

    if from.is_some() || to.is_some() {
        let from_ts = from.map(|raw| parse_date_bound(raw, false)).transpose()?;
        let to_ts = to.map(|raw| parse_date_bound(raw, true)).transpose()?;
        let month_str = month.map(|m| format!("{m:02}"));

        let mut parts = Vec::new();
        if let Some(f) = from {
            parts.push(format!("from {f}"));
        }
        if let Some(t) = to {
            parts.push(format!("to {t}"));
        }
        if let Some(m) = month {
            parts.push(format!("in {}", month_name(m)));
        }

        return Ok(ResolvedPeriod {
            from: from_ts,
            to: to_ts,
            month_str,
            description: parts.join(" "),
        });
    }

    if let Some(m) = month {
        return Ok(ResolvedPeriod {
            from: None,
            to: None,
            month_str: Some(format!("{m:02}")),
            description: format!("{} across all years", month_name(m)),
        });
    }

    let now = laravel::now().timestamp();
    let (since, description) = match range.unwrap_or("all") {
        "7d" => (Some(now.minus(7.days())), "Last 7 days".to_owned()),
        "30d" => (Some(now.minus(30.days())), "Last 30 days".to_owned()),
        "90d" => (Some(now.minus(90.days())), "Last 90 days".to_owned()),
        "365d" | "1y" => (Some(now.minus(365.days())), "Last 365 days".to_owned()),
        "all" => (None, "All time".to_owned()),
        other => {
            return Err(McpActionError::User(format!(
                "Invalid range '{other}': expected one of 7d, 30d, 90d, 365d, all."
            )));
        }
    };

    Ok(ResolvedPeriod {
        from: since,
        to: None,
        month_str: None,
        description,
    })
}

fn parse_date_bound(raw: &str, inclusive_end_of_day: bool) -> Result<Timestamp, McpActionError> {
    let trimmed = raw.trim();

    if let Ok(ts) = trimmed.parse::<Timestamp>() {
        return Ok(ts);
    }

    if let Ok(date) = trimmed.parse::<civil::Date>() {
        let target = if inclusive_end_of_day {
            date.checked_add(1.day())
                .map_err(|_| McpActionError::User(format!("Invalid date '{trimmed}'.")))?
        } else {
            date
        };

        return target
            .in_tz("UTC")
            .map(|zdt| zdt.timestamp())
            .map_err(|_| McpActionError::User(format!("Invalid date '{trimmed}'.")));
    }

    Err(McpActionError::User(format!(
        "Invalid date '{trimmed}': expected YYYY-MM-DD or RFC3339 timestamp."
    )))
}

fn month_name(month: i8) -> &'static str {
    match month {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "Unknown",
    }
}

fn like_pattern(raw: Option<&str>) -> Option<String> {
    let trimmed = raw?.trim();
    if trimmed.is_empty() {
        return None;
    }

    let escaped = trimmed.replace('!', "!!").replace('%', "!%").replace('_', "!_");

    Some(format!("%{escaped}%"))
}

fn now_playing_summary(np: NowPlaying) -> NowPlayingSummary {
    NowPlayingSummary {
        artist_name: np.artist_name,
        track_name: np.track_name,
        release_name: np.release_name,
        source: np.source,
        started_at: np.started_at,
        expires_at: np.expires_at,
    }
}

fn playlist_to_summary(playlist: SpotifyPlaylist) -> SpotifyPlaylistSummary {
    SpotifyPlaylistSummary {
        url: playlist.spotify_url().map(ToOwned::to_owned),
        track_count: playlist.tracks.map(|t| t.total),
        id: playlist.id,
        name: playlist.name,
        description: playlist.description,
        public: playlist.public,
        uri: playlist.uri,
    }
}

fn track_to_result(track: SpotifyTrack) -> Option<SpotifyTrackResult> {
    let id = track.id.clone()?;
    Some(SpotifyTrackResult {
        spotify_uri: format!("spotify:track:{id}"),
        spotify_id: id,
        artist: track.primary_artist(),
        album: track.release_name(),
        isrc: track.isrc(),
        duration_ms: track.duration_ms,
        track: track.name,
    })
}

async fn require_spotify_connection(user_id: i64, config: &Spotify) -> Result<SpotifyConnection, McpActionError> {
    if !config.is_configured() {
        return Err(McpActionError::User(
            "Spotify credentials are not configured on this Rewind server.".to_owned(),
        ));
    }

    let Some(connection) = SpotifyConnection::first_where(SpotifyConnection::user_id.eq(user_id)).await? else {
        return Err(McpActionError::User(
            "No Spotify account is connected to this Rewind account. Connect Spotify in Rewind Settings first."
                .to_owned(),
        ));
    };

    if connection.needs_reauth {
        return Err(McpActionError::User(
            "Spotify authorization has expired. Reconnect Spotify in Rewind Settings.".to_owned(),
        ));
    }

    Ok(connection)
}

async fn run_with_fresh_token<T, F, Fut>(
    connection: &mut SpotifyConnection,
    config: &Spotify,
    operation: F,
) -> Result<T, McpActionError>
where
    F: Fn(String) -> Fut,
    Fut: std::future::Future<Output = Result<T, SpotifyError>>,
{
    if connection.expires_at <= laravel::now().timestamp().plus(2.minutes()) {
        refresh_connection_token(connection, config).await?;
    }

    match operation(connection.access_token.to_string()).await {
        Ok(value) => Ok(value),
        Err(SpotifyError::Unauthorized) => {
            refresh_connection_token(connection, config).await?;
            operation(connection.access_token.to_string())
                .await
                .map_err(McpActionError::from)
        }
        Err(error) => Err(error.into()),
    }
}

async fn refresh_connection_token(connection: &mut SpotifyConnection, config: &Spotify) -> Result<(), McpActionError> {
    let refreshed = match spotify::refresh_access_token(config, &connection.refresh_token).await {
        Ok(tokens) => tokens,
        Err(SpotifyError::AuthRevoked) => {
            let _ = update!(*connection {
                needs_reauth: true,
                last_error: Some(SpotifyError::AuthRevoked.to_string()),
            })
            .await;
            return Err(SpotifyError::AuthRevoked.into());
        }
        Err(error) => return Err(error.into()),
    };

    let new_expires_at = laravel::now().timestamp().plus(refreshed.expires_in.max(60).seconds());
    let new_refresh = refreshed
        .refresh_token
        .unwrap_or_else(|| connection.refresh_token.to_string());
    let new_scopes = refreshed.scope.or_else(|| connection.scopes.clone());

    update!(*connection {
        access_token: refreshed.access_token,
        refresh_token: new_refresh,
        expires_at: new_expires_at,
        scopes: new_scopes,
        needs_reauth: false,
    })
    .await?;

    Ok(())
}

async fn resolve_tracks(
    user_id: i64,
    connection: &mut SpotifyConnection,
    config: &Spotify,
    tracks: Vec<PlaylistTrackInput>,
) -> Result<(Vec<ResolvedTrackSummary>, Vec<UnmatchedTrackSummary>), McpActionError> {
    let mut seen_uris = HashSet::new();
    let mut resolved = Vec::new();
    let mut unmatched = Vec::new();

    for item in tracks {
        if let Some(uri) = normalize_spotify_uri(item.spotify_uri.as_deref(), item.spotify_id.as_deref()) {
            if seen_uris.insert(uri.clone()) {
                resolved.push(ResolvedTrackSummary {
                    artist: item.artist.unwrap_or_default(),
                    track: item.track.unwrap_or_default(),
                    spotify_uri: uri,
                    matched_via: "direct_uri",
                });
            }
            continue;
        }

        let artist = item.artist.as_deref().map(str::trim).filter(|s| !s.is_empty());
        let track = item.track.as_deref().map(str::trim).filter(|s| !s.is_empty());

        let (Some(artist), Some(track)) = (artist, track) else {
            unmatched.push(UnmatchedTrackSummary {
                artist: item.artist,
                track: item.track,
                reason: "Provide either spotify_uri/spotify_id or both artist and track.".to_owned(),
            });
            continue;
        };

        if let Some(stored) = find_stored_spotify_ids(user_id, artist, track).await? {
            if let Some(external_id) = stored.external_id.as_deref().filter(|id| is_spotify_id(id)) {
                let uri = format!("spotify:track:{external_id}");
                if seen_uris.insert(uri.clone()) {
                    resolved.push(ResolvedTrackSummary {
                        artist: artist.to_owned(),
                        track: track.to_owned(),
                        spotify_uri: uri,
                        matched_via: "rewind_history",
                    });
                }
                continue;
            }

            if let Some(isrc) = stored.isrc.as_deref().filter(|v| !v.is_empty()) {
                let query = format!("isrc:{isrc}");
                let candidates = run_with_fresh_token(connection, config, |token| {
                    let query = query.clone();
                    async move { spotify::search_tracks(&token, &query, 3).await }
                })
                .await?;

                if let Some(found) = candidates.into_iter().find(|t| t.id.is_some())
                    && let Some(id) = found.id.clone()
                {
                    let uri = format!("spotify:track:{id}");
                    if seen_uris.insert(uri.clone()) {
                        resolved.push(ResolvedTrackSummary {
                            artist: found.primary_artist(),
                            track: found.name,
                            spotify_uri: uri,
                            matched_via: "spotify_isrc",
                        });
                    }
                    continue;
                }
            }
        }

        let strict_query = format!("track:\"{track}\" artist:\"{artist}\"");
        let mut candidates = run_with_fresh_token(connection, config, |token| {
            let query = strict_query.clone();
            async move { spotify::search_tracks(&token, &query, 5).await }
        })
        .await?;

        if candidates.is_empty() {
            let broad_query = format!("{artist} {track}");
            candidates = run_with_fresh_token(connection, config, |token| {
                let query = broad_query.clone();
                async move { spotify::search_tracks(&token, &query, 5).await }
            })
            .await?;
        }

        if let Some(found) = pick_best_track_match(candidates, artist, track, item.album.as_deref())
            && let Some(id) = found.id.clone()
        {
            let uri = format!("spotify:track:{id}");
            if seen_uris.insert(uri.clone()) {
                resolved.push(ResolvedTrackSummary {
                    artist: found.primary_artist(),
                    track: found.name,
                    spotify_uri: uri,
                    matched_via: "spotify_search",
                });
            }
        } else {
            unmatched.push(UnmatchedTrackSummary {
                artist: Some(artist.to_owned()),
                track: Some(track.to_owned()),
                reason: "No matching track found on Spotify.".to_owned(),
            });
        }
    }

    Ok((resolved, unmatched))
}

async fn find_stored_spotify_ids(user_id: i64, artist: &str, track: &str) -> laravel::Result<Option<StoredTrackIds>> {
    db::query!(
        "SELECT MAX(CASE WHEN source LIKE 'spotify%' AND external_id IS NOT NULL AND external_id != ''
                         THEN external_id ELSE NULL END) AS external_id,
                MAX(CASE WHEN isrc IS NOT NULL AND isrc != '' THEN isrc ELSE NULL END) AS isrc
         FROM listens INDEXED BY listens_user_id_artist_track_nocase_index
         WHERE user_id = {user_id}
           AND artist_name = {artist} COLLATE NOCASE
           AND track_name = {track} COLLATE NOCASE"
    )
    .select_one_as::<StoredTrackIds>()
    .await
    .map(|row| row.filter(|r| r.external_id.is_some() || r.isrc.is_some()))
}

fn normalize_spotify_uri(uri: Option<&str>, id: Option<&str>) -> Option<String> {
    if let Some(raw) = uri.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(track_id) = raw.strip_prefix("spotify:track:")
            && is_spotify_id(track_id)
        {
            return Some(raw.to_owned());
        }
        if is_spotify_id(raw) {
            return Some(format!("spotify:track:{raw}"));
        }
    }

    if let Some(raw_id) = id.map(str::trim).filter(|s| is_spotify_id(s)) {
        return Some(format!("spotify:track:{raw_id}"));
    }

    None
}

fn is_spotify_id(value: &str) -> bool {
    value.len() == 22 && value.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn pick_best_track_match(
    candidates: Vec<SpotifyTrack>,
    artist: &str,
    track: &str,
    album: Option<&str>,
) -> Option<SpotifyTrack> {
    let target_artist = normalize_text(artist);
    let target_track = normalize_text(track);
    let target_album = album.map(normalize_text).filter(|a| !a.is_empty());

    candidates
        .into_iter()
        .filter(|candidate| candidate.id.is_some())
        .filter_map(|candidate| {
            let cand_track = normalize_text(&candidate.name);
            let artist_matches = candidate.artists.iter().any(|a| {
                let norm = normalize_text(&a.name);
                norm == target_artist || norm.contains(&target_artist) || target_artist.contains(&norm)
            });

            let track_matches =
                cand_track == target_track || cand_track.contains(&target_track) || target_track.contains(&cand_track);

            if !artist_matches || !track_matches {
                return None;
            }

            let mut score = 0u32;
            if cand_track == target_track {
                score += 4;
            }
            if candidate
                .artists
                .first()
                .is_some_and(|a| normalize_text(&a.name) == target_artist)
            {
                score += 4;
            }
            if let (Some(wanted), Some(found_album)) = (&target_album, candidate.release_name())
                && normalize_text(&found_album) == *wanted
            {
                score += 2;
            }

            Some((score, candidate))
        })
        .max_by_key(|(score, _)| *score)
        .map(|(_, candidate)| candidate)
}

fn normalize_text(input: &str) -> String {
    input
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
