use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::db;
use laravel::model::{create, row};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::transfer_uploads::arriving;
use crate::models::{SnapshotItem, SnapshotPlaylist, User};

#[laravel::input]
#[validate(authenticated)]
pub struct StoreUploadBatch {
    /// Set when the items are the songs of a playlist.
    pub playlist: Option<UploadPlaylist>,
    #[validate(max_items(500))]
    pub items: Vec<UploadItem>,
}

#[laravel::input]
pub struct UploadPlaylist {
    #[validate(required, max_length(255))]
    pub external_id: String,
    #[validate(required, max_length(500))]
    pub name: String,
    #[validate(max_length(2000))]
    pub description: Option<String>,
}

#[laravel::input]
pub struct UploadItem {
    #[validate(required, one_of(["saved_track", "saved_album", "followed_artist", "playlist_track"]))]
    pub kind: String,
    #[validate(min_value(0))]
    pub position: i64,
    #[validate(max_length(255))]
    pub external_id: Option<String>,
    #[validate(max_length(32))]
    pub isrc: Option<String>,
    #[validate(required, max_length(500))]
    pub name: String,
    #[validate(max_length(500))]
    pub artist_name: Option<String>,
    #[validate(max_length(500))]
    pub album_name: Option<String>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(snapshot_id): Params<i64>,
    Valid(batch): Valid<StoreUploadBatch>,
) -> laravel::Result<Json<Value>> {
    let upload = arriving(&user, snapshot_id).await?;
    let in_playlist = batch.playlist.is_some();
    if batch
        .items
        .iter()
        .any(|item| (item.kind == SnapshotItem::PLAYLIST_TRACK) != in_playlist)
    {
        return Err(laravel::abort(422));
    }

    db::transaction_with_attempts(3, async |_tx| {
        let playlist_id = match &batch.playlist {
            Some(playlist) => Some(playlist_id(upload.id, playlist).await?),
            None => None,
        };

        // A batch the phone sends again, having missed the reply, replaces itself.
        let mut positions: HashMap<&str, Vec<i64>> = HashMap::new();
        for item in &batch.items {
            positions.entry(&item.kind).or_default().push(item.position);
        }
        for (kind, positions) in positions {
            SnapshotItem::query()
                .filter(
                    SnapshotItem::library_snapshot_id.eq(upload.id)
                        & SnapshotItem::kind.eq(kind)
                        & SnapshotItem::snapshot_playlist_id.eq(playlist_id)
                        & SnapshotItem::position.is_in(positions),
                )
                .delete()
                .await?;
        }

        if !batch.items.is_empty() {
            let rows = batch.items.iter().map(|item| {
                row!(SnapshotItem {
                    library_snapshot_id: upload.id,
                    snapshot_playlist_id: playlist_id,
                    kind: item.kind.clone(),
                    position: item.position,
                    external_id: item.external_id.clone(),
                    isrc: item.isrc.clone(),
                    name: item.name.clone(),
                    artist_name: item.artist_name.clone(),
                    album_name: item.album_name.clone(),
                    added_at: None::<String>,
                })
            });
            SnapshotItem::insert(rows).await?;
        }

        Ok(())
    })
    .await?;

    Ok(Json(json!({ "received": batch.items.len() })))
}

async fn playlist_id(snapshot_id: i64, playlist: &UploadPlaylist) -> laravel::Result<i64> {
    let existing = SnapshotPlaylist::first_where(
        SnapshotPlaylist::library_snapshot_id.eq(snapshot_id)
            & SnapshotPlaylist::external_id.eq(playlist.external_id.clone()),
    )
    .await?;
    if let Some(existing) = existing {
        return Ok(existing.id);
    }

    let created = create!(SnapshotPlaylist {
        library_snapshot_id: snapshot_id,
        external_id: playlist.external_id.clone(),
        name: playlist.name.clone(),
        description: playlist.description.clone(),
        readable: true,
        reported_total: 0,
    })
    .await?;

    Ok(created.id)
}
