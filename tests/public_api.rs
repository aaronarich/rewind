use app::models::{Listen, NowPlaying, NowPlayingTrack, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn public_api_serves_paginated_recent_stats_and_isolates_users(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { username: "aaron" }).await?;
    let other = create!(User::factory() { username: "other" }).await?;
    let now = laravel::now().timestamp();

    create!(Listen {
        user: &user,
        artist_name: "Radiohead",
        track_name: "Reckoner",
        release_name: Some("In Rainbows"),
        duration_ms: Some(290_000),
        source: "spotify",
        played_at: now.minus(1.day()),
    })
    .await?;

    create!(Listen {
        user: &user,
        artist_name: "Radiohead",
        track_name: "Nude",
        release_name: Some("In Rainbows"),
        duration_ms: Some(255_000),
        source: "spotify",
        played_at: now.minus(2.days()),
    })
    .await?;

    create!(Listen {
        user: &user,
        artist_name: "Boards of Canada",
        track_name: "Roygbiv",
        release_name: Some("Music Has the Right to Children"),
        duration_ms: Some(151_000),
        source: "listenbrainz",
        played_at: now.minus(45.days()),
    })
    .await?;

    // Another user's listens must never bleed into aaron's endpoints.
    create!(Listen {
        user: &other,
        artist_name: "Other Artist",
        track_name: "Other Track",
        source: "spotify",
        played_at: now.minus(1.hour()),
    })
    .await?;

    // Case-insensitive username lookup & page 1
    app.get("/api/users/AARON/recent?limit=2&page=1")
        .await
        .assert_ok()
        .assert_header("cache-control", "public, max-age=30, stale-while-revalidate=60")
        .assert_json_path("total", 3)
        .assert_json_path("listens.0.track", "Reckoner")
        .assert_json_path("listens.1.track", "Nude");

    // Page 2
    app.get("/api/users/aaron/recent?limit=2&page=2")
        .await
        .assert_ok()
        .assert_json_path("page", 2)
        .assert_json_path("listens.0.track", "Roygbiv");

    // Out-of-bounds limit falls back cleanly to default (20)
    app.get("/api/users/aaron/recent?limit=9999")
        .await
        .assert_ok()
        .assert_json_path("limit", 20);

    app.get("/api/users/aaron/stats?range=7d")
        .await
        .assert_ok()
        .assert_json_path("stats.total_listens", 2)
        .assert_json_path("stats.unique_artists", 1)
        .assert_json_path("stats.top_artists.0.artist_name", "Radiohead")
        .assert_json_path("stats.top_artists.0.plays", 2);

    app.get("/api/users/aaron/stats?range=all")
        .await
        .assert_ok()
        .assert_json_path("stats.total_listens", 3)
        .assert_json_path("stats.unique_artists", 2);

    app.get("/api/users/nobody/recent").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn private_profiles_return_404_on_public_api_and_can_be_toggled(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory().private_profile() { username: "privateuser" }).await?;

    app.get("/api/users/privateuser/recent").await.assert_not_found();
    app.get("/api/users/privateuser/now-playing").await.assert_not_found();
    app.get("/api/users/privateuser/stats").await.assert_not_found();

    app.patch("/settings/visibility")
        .acting_as(&user)
        .json(json!({ "public_profile": true }))
        .await
        .assert_redirect_to("/settings");

    app.get("/api/users/privateuser/recent").await.assert_ok();

    let refreshed = User::find_or_fail(user.id).await?;
    assert!(refreshed.public_profile);

    app.patch("/settings/visibility")
        .acting_as(&refreshed)
        .json(json!({ "public_profile": false }))
        .await
        .assert_redirect_to("/settings");

    app.get("/api/users/privateuser/recent").await.assert_not_found();
    app.get("/api/users/privateuser/now-playing").await.assert_not_found();
    app.get("/api/users/privateuser/stats").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn public_now_playing_expires_after_track_duration(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { username: "vinylfan" }).await?;

    NowPlaying::set_for(
        user.id,
        NowPlayingTrack {
            artist_name: "Daft Punk".to_owned(),
            track_name: "Digital Love".to_owned(),
            release_name: Some("Discovery".to_owned()),
            duration_ms: Some(180_000),
            source: "spotify".to_owned(),
            artwork_url: None,
        },
    )
    .await?;

    app.get("/api/users/vinylfan/now-playing")
        .await
        .assert_ok()
        .assert_json_path("playing", true)
        .assert_json_path("track.track", "Digital Love");

    app.travel(5.minutes());

    app.get("/api/users/vinylfan/now-playing")
        .await
        .assert_ok()
        .assert_json_path("playing", false)
        .assert_json_path("track", json!(null));

    Ok(())
}
