use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::public_api;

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

    route.fallback(async || laravel::abort(404));
}
