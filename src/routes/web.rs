use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{PreventRequestForgery, Throttle};
use laravel::prelude::*;

use crate::http::handlers::{
    albums, api_tokens, apple_snapshot_additions, apple_snapshot_matches, apple_snapshots, artists, auth, dashboard,
    history, library_snapshots, listens, profile_visibility, profiles, settings, spotify_connections, tracks, welcome,
};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route
        .get("/user/{username}", profiles::show)
        .middleware(Throttle::per_minute(180).bucket("public-profile"));
    route
        .middleware(Throttle::per_minute(120).bucket("public-library"))
        .group(|route| {
            route.get("/user/{username}/artist", artists::show);
            route.get("/user/{username}/album", albums::show);
            route.get("/user/{username}/track", tracks::show);
        });

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::show_login);
        route
            .post("/login", auth::login)
            .middleware(Throttle::per_minute(10).bucket("auth"));
        route.get("/register", auth::show_register);
        route
            .post("/register", auth::register)
            .middleware(Throttle::per_minute(10).bucket("auth"));
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", auth::logout);

        route.get("/dashboard", dashboard::show);
        route.get("/history", history::index);
        route.delete("/listens/{listen}", listens::destroy);

        route.get("/library", library_snapshots::show);
        route
            .post("/library/snapshot", library_snapshots::store)
            .middleware(Throttle::per_minute(3).bucket("library-snapshot"));
        route.delete("/library/snapshot", library_snapshots::destroy);
        route
            .middleware(Throttle::per_minute(6).bucket("library-upload"))
            .group(|route| {
                route.post("/library/apple/matches", apple_snapshot_matches::store);
                route.post("/library/apple/additions", apple_snapshot_additions::store);
            });
        route.delete("/library/apple", apple_snapshots::destroy);

        route.get("/settings", settings::show);
        route.patch("/settings/visibility", profile_visibility::update);
        route.post("/settings/tokens", api_tokens::store);
        route.delete("/settings/tokens/{api_token}", api_tokens::destroy);

        route.get("/connections/spotify/redirect", spotify_connections::redirect);
        route.get("/connections/spotify/callback", spotify_connections::callback);
        route
            .post("/connections/spotify/sync", spotify_connections::sync)
            .middleware(Throttle::per_minute(3).bucket("spotify-sync"));
        route.delete("/connections/spotify", spotify_connections::destroy);
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
