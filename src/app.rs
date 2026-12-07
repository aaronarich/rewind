use laravel::foundation::ApplicationBuilder;
use laravel::prelude::*;
use laravel::{Application, inertia, model};

use crate::http::middleware::{HandleInertiaRequests, cache_immutable_assets};
use crate::models::User;
use crate::routes;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .routes(routes::listenbrainz::routes)
                .routes(routes::mcp::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            // Trust local loopback reverse proxies (e.g. cloudflared on the Raspberry Pi).
            middleware.trust_proxies(["127.0.0.1", "::1"]);

            middleware.append(cache_immutable_assets);

            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests));
            });
        })
        .with_errors(|errors, _| {
            errors.respond(|response, _error, request| {
                if response.status() == 419 && request.header("X-Inertia").is_some() {
                    return Redirect::back()
                        .status(303)
                        .with("status", "Your session expired. Please try again.")
                        .into_response();
                }

                response
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
