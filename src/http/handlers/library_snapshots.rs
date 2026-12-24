use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::{Dates, ToSpan};
use serde::Serialize;

use crate::http::handlers::apple_snapshots;
use crate::jobs::SnapshotLibrary;
use crate::models::{LibrarySnapshot, SpotifyConnection, User};

/// A run older than this has lost its worker, so a new one may replace it.
const STALE_AFTER_MINUTES: i64 = 35;

#[derive(Serialize, db::FromRow)]
struct KindCount {
    kind: String,
    total: i64,
    without_isrc: i64,
}

#[derive(Serialize, db::FromRow)]
struct AppleKind {
    kind: String,
    total: i64,
    looked_up: i64,
    found: i64,
    added: i64,
}

#[derive(Serialize, db::FromRow)]
struct ApplePlaylist {
    id: i64,
    name: String,
    total: i64,
    found: i64,
    added: i64,
}

#[derive(Serialize, db::FromRow)]
struct Missing {
    kind: String,
    name: String,
    artist_name: Option<String>,
}

/// The most "not found" rows sent to the page.
const MISSING_SHOWN: i64 = 500;

#[derive(Serialize)]
struct AppleUpload {
    snapshot: LibrarySnapshot,
    working: bool,
    counts: Vec<AppleKind>,
    playlists: Vec<ApplePlaylist>,
    missing: Vec<Missing>,
}

#[derive(Serialize, db::FromRow)]
struct PlaylistSummary {
    id: i64,
    name: String,
    readable: bool,
    reported_total: i64,
    copied: i64,
}

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let connection = SpotifyConnection::first_where(SpotifyConnection::user_id.eq(user.id)).await?;
    let snapshot = spotify_snapshot(user.id).await?;
    let apple = apple_upload(user.id).await?;

    let mut counts = Vec::new();
    let mut playlists = Vec::new();
    if let Some(snapshot) = &snapshot {
        let snapshot_id = snapshot.id;

        counts = db::query!(
            "SELECT kind, COUNT(*) AS total,
                    SUM(CASE WHEN kind IN ('saved_track', 'playlist_track') AND isrc IS NULL THEN 1 ELSE 0 END) AS without_isrc
             FROM snapshot_items
             WHERE library_snapshot_id = {snapshot_id}
             GROUP BY kind"
        )
        .select_as::<KindCount>()
        .await?;

        playlists = db::query!(
            "SELECT p.id, p.name, p.readable, p.reported_total,
                    (SELECT COUNT(*) FROM snapshot_items i WHERE i.snapshot_playlist_id = p.id) AS copied
             FROM snapshot_playlists p
             WHERE p.library_snapshot_id = {snapshot_id}
             ORDER BY p.name COLLATE NOCASE, p.id"
        )
        .select_as::<PlaylistSummary>()
        .await?;
    }

    Ok(inertia::render(
        "Library",
        props! {
            connected => connection.as_ref().is_some_and(|c| !c.needs_reauth),
            has_scopes => connection.as_ref().is_some_and(SpotifyConnection::has_library_scopes),
            can_add => connection.as_ref().is_some_and(|c| !c.needs_reauth && c.has_library_write_scopes()),
            running => snapshot.as_ref().is_some_and(is_running),
            apple,
            snapshot,
            counts,
            playlists,
        },
    ))
}

pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let connection = SpotifyConnection::first_where(SpotifyConnection::user_id.eq(user.id)).await?;
    if !connection.is_some_and(|c| !c.needs_reauth && c.has_library_scopes()) {
        inertia::flash("toast", "Reconnect Spotify to let Rewind read your library.")?;
        return Ok(redirect!(show));
    }

    if let Some(existing) = spotify_snapshot(user.id).await? {
        if is_running(&existing) {
            inertia::flash("toast", "A snapshot is already running.")?;
            return Ok(redirect!(show));
        }
        existing.delete().await?;
    }

    let snapshot = create!(LibrarySnapshot {
        user_id: user.id,
        status: LibrarySnapshot::RUNNING,
    })
    .await?;

    SnapshotLibrary {
        snapshot_id: snapshot.id,
    }
    .dispatch()
    .await?;

    Ok(redirect!(show))
}

pub async fn destroy(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    if let Some(snapshot) = spotify_snapshot(user.id).await? {
        snapshot.delete().await?;
        inertia::flash("toast", "Snapshot discarded.")?;
    }

    Ok(redirect!(show))
}

async fn spotify_snapshot(user_id: i64) -> laravel::Result<Option<LibrarySnapshot>> {
    LibrarySnapshot::first_where(
        LibrarySnapshot::user_id.eq(user_id) & LibrarySnapshot::source.eq(LibrarySnapshot::SPOTIFY),
    )
    .await
}

async fn apple_upload(user_id: i64) -> laravel::Result<Option<AppleUpload>> {
    let Some(snapshot) = apple_snapshots::uploaded(user_id).await? else {
        return Ok(None);
    };
    let snapshot_id = snapshot.id;

    let counts = db::query!(
        "SELECT kind, COUNT(*) AS total,
                SUM(match_id IS NOT NULL) AS looked_up,
                SUM(match_id IS NOT NULL AND match_id <> '') AS found,
                SUM(added) AS added
         FROM snapshot_items
         WHERE library_snapshot_id = {snapshot_id}
         GROUP BY kind"
    )
    .select_as::<AppleKind>()
    .await?;

    let playlists = db::query!(
        "SELECT p.id, p.name, COUNT(i.id) AS total,
                COALESCE(SUM(i.match_id <> ''), 0) AS found,
                COALESCE(SUM(i.added), 0) AS added
         FROM snapshot_playlists p
         LEFT JOIN snapshot_items i ON i.snapshot_playlist_id = p.id
         WHERE p.library_snapshot_id = {snapshot_id}
         GROUP BY p.id, p.name
         ORDER BY p.name COLLATE NOCASE, p.id"
    )
    .select_as::<ApplePlaylist>()
    .await?;

    // A song liked and in three playlists is one thing that could not be found.
    let missing = db::query!(
        "SELECT DISTINCT CASE kind WHEN 'playlist_track' THEN 'saved_track' ELSE kind END AS kind,
                name, artist_name
         FROM snapshot_items
         WHERE library_snapshot_id = {snapshot_id} AND match_id = ''
         ORDER BY name COLLATE NOCASE, artist_name COLLATE NOCASE
         LIMIT {MISSING_SHOWN}"
    )
    .select_as::<Missing>()
    .await?;

    Ok(Some(AppleUpload {
        working: apple_snapshots::is_working(&snapshot),
        snapshot,
        counts,
        playlists,
        missing,
    }))
}

fn is_running(snapshot: &LibrarySnapshot) -> bool {
    snapshot.status == LibrarySnapshot::RUNNING
        && snapshot.created_at > laravel::now().timestamp().minus(STALE_AFTER_MINUTES.minutes())
}
