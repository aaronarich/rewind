//! The Spotify library snapshot as JSON, for the iOS app to match and add to Apple Music.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};

use crate::models::{LibrarySnapshot, SnapshotItem, SnapshotPlaylist, User};

#[laravel::query]
pub struct TransferItemsQuery {
    #[default = 0]
    #[validate(min_value(0))]
    pub after_id: i64,
    #[default = 500]
    #[validate(min_value(1), max_value(1000))]
    pub limit: u64,
}

#[derive(Serialize)]
struct Playlist {
    id: i64,
    external_id: String,
    name: String,
    description: Option<String>,
    readable: bool,
}

#[derive(Serialize)]
struct Item {
    id: i64,
    playlist_id: Option<i64>,
    kind: String,
    position: i64,
    isrc: Option<String>,
    name: String,
    artist_name: Option<String>,
    album_name: Option<String>,
}

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let snapshot = completed_snapshot(user.id).await?;
    let playlists: Vec<Playlist> = SnapshotPlaylist::query()
        .filter(SnapshotPlaylist::library_snapshot_id.eq(snapshot.id))
        .order_by(SnapshotPlaylist::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|playlist| Playlist {
            id: playlist.id,
            external_id: playlist.external_id,
            name: playlist.name,
            description: playlist.description,
            readable: playlist.readable,
        })
        .collect();

    Ok(Json(json!({
        "snapshot_id": snapshot.id,
        "completed_at": snapshot.completed_at,
        "playlists": playlists,
    })))
}

pub async fn items(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<TransferItemsQuery>,
) -> laravel::Result<Json<Value>> {
    let snapshot = completed_snapshot(user.id).await?;
    let mut rows = SnapshotItem::query()
        .filter(SnapshotItem::library_snapshot_id.eq(snapshot.id) & SnapshotItem::id.gt(query.after_id))
        .order_by(SnapshotItem::id.asc())
        .limit(query.limit + 1)
        .get()
        .await?;

    let has_more = rows.len() as u64 > query.limit;
    rows.truncate(query.limit as usize);
    let next_after_id = rows.last().map_or(query.after_id, |row| row.id);
    let items: Vec<Item> = rows
        .into_iter()
        .map(|row| Item {
            id: row.id,
            playlist_id: row.snapshot_playlist_id,
            kind: row.kind,
            position: row.position,
            isrc: row.isrc,
            name: row.name,
            artist_name: row.artist_name,
            album_name: row.album_name,
        })
        .collect();

    Ok(Json(json!({
        "snapshot_id": snapshot.id,
        "next_after_id": next_after_id,
        "has_more": has_more,
        "items": items,
    })))
}

async fn completed_snapshot(user_id: i64) -> laravel::Result<LibrarySnapshot> {
    LibrarySnapshot::first_where(
        LibrarySnapshot::user_id.eq(user_id)
            & LibrarySnapshot::source.eq(LibrarySnapshot::SPOTIFY)
            & LibrarySnapshot::status.eq(LibrarySnapshot::COMPLETE),
    )
    .await?
    .ok_or_else(|| laravel::abort(404))
}
