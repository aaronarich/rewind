//! Puts a finished Apple Music upload in place of the last one, keeping what was already done on Spotify.

use std::collections::HashMap;

use laravel::db;
use laravel::model::update;

use crate::models::{LibrarySnapshot, SnapshotItem, SnapshotPlaylist};

const CHUNK: usize = 500;

/// What an item is, whatever upload or playlist it is in.
type Key = (bool, Option<String>, Option<(String, Option<String>)>);

fn key(item: &SnapshotItem) -> Key {
    let song = item.kind == SnapshotItem::SAVED_TRACK || item.kind == SnapshotItem::PLAYLIST_TRACK;
    let isrc = song.then(|| item.isrc.clone()).flatten();
    let by_name = isrc.is_none().then(|| (item.name.clone(), item.artist_name.clone()));

    (song, isrc, by_name)
}

pub async fn complete_upload(upload: LibrarySnapshot) -> laravel::Result<()> {
    let (user_id, upload_id) = (upload.user_id, upload.id);

    db::transaction_with_attempts(3, async |_tx| {
        let mut upload = LibrarySnapshot::find_or_fail(upload_id).await?;
        let previous = LibrarySnapshot::first_where(
            LibrarySnapshot::user_id.eq(user_id) & LibrarySnapshot::source.eq(LibrarySnapshot::APPLE_MUSIC),
        )
        .await?;

        if let Some(previous) = previous {
            carry_over(previous.id, upload_id).await?;
            previous.delete().await?;
        }

        update!(upload {
            source: LibrarySnapshot::APPLE_MUSIC.to_owned(),
            status: LibrarySnapshot::COMPLETE.to_owned(),
            completed_at: Some(laravel::now().timestamp()),
        })
        .await?;

        Ok(())
    })
    .await
}

/// Copies Spotify matches, what has been added and the playlists already made. Without this, uploading
/// again would search for everything again and make every playlist a second time.
async fn carry_over(from: i64, to: i64) -> laravel::Result<()> {
    let old_playlists = playlists(from).await?;
    let new_playlists = playlists(to).await?;
    let old_names: HashMap<i64, &str> = old_playlists.iter().map(|p| (p.id, p.external_id.as_str())).collect();
    let new_names: HashMap<i64, &str> = new_playlists.iter().map(|p| (p.id, p.external_id.as_str())).collect();

    for playlist in &new_playlists {
        let made = old_playlists
            .iter()
            .find(|old| old.external_id == playlist.external_id)
            .and_then(|old| old.target_id.clone());
        if let Some(target_id) = made {
            SnapshotPlaylist::query()
                .filter(SnapshotPlaylist::id.eq(playlist.id))
                .update()
                .target_id(Some(target_id))
                .await?;
        }
    }

    let mut matches = HashMap::new();
    // How many times each thing has been added to each place: a playlist can hold a song twice.
    let mut added: HashMap<(Option<&str>, String, Key), usize> = HashMap::new();
    let old_items = items(from).await?;
    for item in &old_items {
        if let Some(found) = item.match_id.as_ref().filter(|found| !found.is_empty()) {
            matches.insert(key(item), found.clone());
        }
        if item.added {
            let place = item.snapshot_playlist_id.and_then(|id| old_names.get(&id).copied());
            *added.entry((place, item.kind.clone(), key(item))).or_default() += 1;
        }
    }

    let mut found: HashMap<String, Vec<i64>> = HashMap::new();
    let mut done = Vec::new();
    for item in items(to).await? {
        if let Some(uri) = matches.get(&key(&item)) {
            found.entry(uri.clone()).or_default().push(item.id);
        }
        let place = item.snapshot_playlist_id.and_then(|id| new_names.get(&id).copied());
        if let Some(count) = added.get_mut(&(place, item.kind.clone(), key(&item)))
            && *count > 0
        {
            *count -= 1;
            done.push(item.id);
        }
    }

    for (uri, ids) in found {
        for chunk in ids.chunks(CHUNK) {
            SnapshotItem::query()
                .filter(SnapshotItem::id.is_in(chunk))
                .update()
                .match_id(Some(uri.clone()))
                .await?;
        }
    }
    for chunk in done.chunks(CHUNK) {
        SnapshotItem::query()
            .filter(SnapshotItem::id.is_in(chunk))
            .update()
            .added(true)
            .await?;
    }

    Ok(())
}

async fn playlists(snapshot_id: i64) -> laravel::Result<Vec<SnapshotPlaylist>> {
    Ok(SnapshotPlaylist::query()
        .filter(SnapshotPlaylist::library_snapshot_id.eq(snapshot_id))
        .get()
        .await?
        .into_iter()
        .collect())
}

async fn items(snapshot_id: i64) -> laravel::Result<Vec<SnapshotItem>> {
    Ok(SnapshotItem::query()
        .filter(SnapshotItem::library_snapshot_id.eq(snapshot_id))
        .order_by(SnapshotItem::position.asc())
        .get()
        .await?
        .into_iter()
        .collect())
}
