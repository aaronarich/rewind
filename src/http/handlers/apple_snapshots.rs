//! The Apple Music library uploaded from the phone, and starting its two steps on Spotify.

use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia;
use laravel::prelude::*;
use laravel::time::{Dates, ToSpan};

use crate::http::handlers::library_snapshots;
use crate::jobs::TransferToSpotify;
use crate::models::{LibrarySnapshot, SnapshotItem, SpotifyConnection, User};

/// An upload untouched for this long has lost its worker, so it may be started again.
const STALE_AFTER_MINUTES: i64 = 60;

pub async fn destroy(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let discarded = LibrarySnapshot::query()
        .filter(
            LibrarySnapshot::user_id.eq(user.id)
                & LibrarySnapshot::source.is_in([LibrarySnapshot::APPLE_MUSIC, LibrarySnapshot::APPLE_UPLOAD]),
        )
        .delete()
        .await?;
    if discarded > 0 {
        inertia::flash("toast", "Apple Music upload discarded.")?;
    }

    Ok(redirect!(library_snapshots::show))
}

pub async fn uploaded(user_id: i64) -> laravel::Result<Option<LibrarySnapshot>> {
    LibrarySnapshot::first_where(
        LibrarySnapshot::user_id.eq(user_id) & LibrarySnapshot::source.eq(LibrarySnapshot::APPLE_MUSIC),
    )
    .await
}

pub fn is_working(snapshot: &LibrarySnapshot) -> bool {
    let busy = matches!(
        snapshot.transfer_status.as_deref(),
        Some(LibrarySnapshot::MATCHING | LibrarySnapshot::ADDING)
    );
    let now = laravel::now().timestamp();
    let paused = snapshot.transfer_resumes_at.is_some_and(|resumes| resumes > now);

    busy && (paused || snapshot.updated_at > now.minus(STALE_AFTER_MINUTES.minutes()))
}

/// Puts the upload into a phase and queues the work, unless it is already being worked on.
pub async fn start(user: &User, phase: &str) -> laravel::Result<()> {
    let connection = SpotifyConnection::first_where(SpotifyConnection::user_id.eq(user.id)).await?;
    if !connection.is_some_and(|c| !c.needs_reauth && c.has_library_write_scopes()) {
        inertia::flash("toast", "Reconnect Spotify to let Rewind add to your library.")?;
        return Ok(());
    }

    let queued = db::transaction_with_attempts(3, async |_tx| {
        let Some(snapshot) = uploaded(user.id).await? else {
            return Ok(None);
        };
        if is_working(&snapshot) {
            return Ok(None);
        }
        // Adding needs every item looked up first, so nothing is added that was not shown.
        if phase == LibrarySnapshot::ADDING {
            let unmatched = SnapshotItem::query()
                .filter(SnapshotItem::library_snapshot_id.eq(snapshot.id) & SnapshotItem::match_id.is_null())
                .exists()
                .await?;
            if unmatched {
                return Ok(None);
            }
        }

        LibrarySnapshot::query()
            .filter(LibrarySnapshot::id.eq(snapshot.id))
            .update()
            .transfer_status(Some(phase.to_owned()))
            .transfer_note(None::<String>)
            .transfer_resumes_at(None::<laravel::time::Timestamp>)
            .await?;

        Ok(Some(snapshot.id))
    })
    .await?;

    if let Some(snapshot_id) = queued {
        TransferToSpotify { snapshot_id }.dispatch().await?;
    }

    Ok(())
}
