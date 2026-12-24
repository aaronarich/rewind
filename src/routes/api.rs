use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use crate::http::guards::ApiTokens;
use crate::http::handlers::{
    public_api, transfer, transfer_upload_batches, transfer_upload_completions, transfer_uploads,
};
use crate::http::middleware::force_json;

pub fn routes(route: &mut Router) {
    route.get("/version", async || {
        Json(json!({
            "app": env!("CARGO_PKG_NAME"),
            "version": env!("CARGO_PKG_VERSION"),
            "laravel": laravel::VERSION,
        }))
    });

    route
        .prefix("/users/{username}")
        .middleware(Throttle::per_minute(60).bucket("public-api"))
        .group(|route| {
            route.get("/now-playing", public_api::now_playing);
            route.get("/recent", public_api::recent);
            route.get("/stats", public_api::stats);
        });

    route
        .prefix("/transfer")
        .middleware(force_json)
        .middleware(Authenticate::via::<ApiTokens>())
        .middleware(Throttle::per_minute(120).bucket("transfer"))
        .group(|route| {
            route.get("/", transfer::show);
            route.get("/items", transfer::items);
        });

    // A large library with many playlists is many small requests.
    route
        .prefix("/transfer/uploads")
        .middleware(force_json)
        .middleware(Authenticate::via::<ApiTokens>())
        .middleware(Throttle::per_minute(600).bucket("transfer-upload"))
        .group(|route| {
            route.post("/", transfer_uploads::store);
            route.post("/{snapshot_id}/batches", transfer_upload_batches::store);
            route.post("/{snapshot_id}/completion", transfer_upload_completions::store);
        });

    route.fallback(async || laravel::abort(404));
}
