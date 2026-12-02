use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::guards::ApiTokens;
use crate::http::handlers::listenbrainz;
use crate::http::middleware::force_json;

pub fn routes(route: &mut Router) {
    route.prefix("/1").middleware(force_json).group(|route| {
        route
            .get("/validate-token", listenbrainz::validate_token)
            .middleware(Throttle::per_minute(60).bucket("lb-validate"));

        route
            .middleware(Authenticate::via::<ApiTokens>())
            .middleware(Throttle::per_minute(60).bucket("lb-submit"))
            .group(|route| {
                route.post("/submit-listens", listenbrainz::submit_listens);
            });
    });
}
