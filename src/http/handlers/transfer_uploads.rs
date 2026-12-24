//! The iOS app sends an Apple Music library here in pieces: start an upload, send batches, complete it.

use laravel::auth::Authenticated;
use laravel::model::create;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::{LibrarySnapshot, User};

pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    LibrarySnapshot::query()
        .filter(LibrarySnapshot::user_id.eq(user.id) & LibrarySnapshot::source.eq(LibrarySnapshot::APPLE_UPLOAD))
        .delete()
        .await?;

    let upload = create!(LibrarySnapshot {
        user_id: user.id,
        status: LibrarySnapshot::RUNNING,
        source: LibrarySnapshot::APPLE_UPLOAD,
    })
    .await?;

    Ok(Json(json!({ "snapshot_id": upload.id })))
}

/// The user's own upload that is still arriving, or a 404.
pub async fn arriving(user: &User, snapshot_id: i64) -> laravel::Result<LibrarySnapshot> {
    LibrarySnapshot::first_where(
        LibrarySnapshot::id.eq(snapshot_id)
            & LibrarySnapshot::user_id.eq(user.id)
            & LibrarySnapshot::source.eq(LibrarySnapshot::APPLE_UPLOAD),
    )
    .await?
    .ok_or_else(|| laravel::abort(404))
}
