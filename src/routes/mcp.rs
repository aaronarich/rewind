use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::guards::ApiTokens;
use crate::http::handlers::mcp;
use crate::http::middleware::force_json;

pub fn routes(route: &mut Router) {
    route
        .middleware(force_json)
        .middleware(Authenticate::via::<ApiTokens>())
        .middleware(Throttle::per_minute(120).bucket("mcp"))
        .group(|route| {
            route.post("/mcp", mcp::handle);
            route.get("/mcp", mcp::method_not_allowed);
            route.delete("/mcp", mcp::method_not_allowed);
        });
}
