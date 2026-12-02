use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{api_tokens, auth, dashboard, history, listens, settings, spotify_connections, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::show_login);
        route.post("/login", auth::login);
        route.get("/register", auth::show_register);
        route.post("/register", auth::register);
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", auth::logout);

        route.get("/dashboard", dashboard::show);
        route.get("/history", history::index);
        route.delete("/listens/{listen}", listens::destroy);

        route.get("/settings", settings::show);
        route.post("/settings/tokens", api_tokens::store);
        route.delete("/settings/tokens/{api_token}", api_tokens::destroy);

        route.get("/connections/spotify/redirect", spotify_connections::redirect);
        route.get("/connections/spotify/callback", spotify_connections::callback);
        route.post("/connections/spotify/sync", spotify_connections::sync);
        route.delete("/connections/spotify", spotify_connections::destroy);
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
