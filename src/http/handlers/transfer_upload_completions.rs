use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::complete_upload::complete_upload;
use crate::http::handlers::transfer_uploads::arriving;
use crate::models::User;

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(snapshot_id): Params<i64>,
) -> laravel::Result<Json<Value>> {
    complete_upload(arriving(&user, snapshot_id).await?).await?;

    Ok(Json(json!({ "snapshot_id": snapshot_id })))
}
