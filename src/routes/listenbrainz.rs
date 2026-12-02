use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::guards::ApiTokens;
use crate::http::handlers::listenbrainz;
use crate::http::middleware::force_json;

pub fn routes(route: &mut Router) {
    route.prefix("/1").middleware(force_json).group(|route| {
        route.get("/validate-token", listenbrainz::validate_token);

        route.middleware(Authenticate::via::<ApiTokens>()).group(|route| {
            route.post("/submit-listens", listenbrainz::submit_listens);
        });
    });
}
