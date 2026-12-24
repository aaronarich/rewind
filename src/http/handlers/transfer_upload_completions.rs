use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::complete_upload::complete_upload;
use crate::http::handlers::apple_snapshots;
use crate::http::handlers::transfer_uploads::arriving;
use crate::models::{LibrarySnapshot, User};

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(snapshot_id): Params<i64>,
) -> laravel::Result<Json<Value>> {
    let upload = arriving(&user, snapshot_id).await?;
    // Replacing an upload mid-way through being added would lose track of the playlists just made.
    let adding = apple_snapshots::uploaded(user.id).await?.is_some_and(|previous| {
        previous.transfer_status.as_deref() == Some(LibrarySnapshot::ADDING) && apple_snapshots::is_working(&previous)
    });
    if adding {
        return Err(laravel::abort(409));
    }
    complete_upload(upload).await?;

    Ok(Json(json!({ "snapshot_id": snapshot_id })))
}
