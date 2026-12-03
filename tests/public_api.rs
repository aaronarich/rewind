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
        .assert_json_path("stats.top_artists.0.artist", "Radiohead")
        .assert_json_path("stats.top_artists.0.plays", 2)
        .assert_json_path("stats.top_tracks.0.artist", "Radiohead")
        .assert_json_path("stats.top_tracks.0.track", "Nude")
        .assert_json_path("stats.top_tracks.0.album", "In Rainbows")
        .assert_json_path("stats.top_albums.0.artist", "Radiohead")
        .assert_json_path("stats.top_albums.0.album", "In Rainbows");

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
async fn public_now_playing_expires_after_track_duration_and_includes_last_listen_when_idle(
    app: Application,
) -> laravel::Result<()> {
    let user = create!(User::factory() { username: "vinylfan" }).await?;
    let now = laravel::now().timestamp();

    // Idle with no listens yet returns null for both track and last_listen.
    app.get("/api/users/vinylfan/now-playing")
        .await
        .assert_ok()
        .assert_json_path("playing", false)
        .assert_json_path("track", json!(null))
        .assert_json_path("last_listen", json!(null));

    create!(Listen {
        user: &user,
        artist_name: "Daft Punk",
        track_name: "Aerodynamic",
        release_name: Some("Discovery"),
        duration_ms: Some(212_000),
        source: "spotify",
        played_at: now.minus(10.minutes()),
    })
    .await?;

    create!(Listen {
        user: &user,
        artist_name: "Daft Punk",
        track_name: "One More Time",
        release_name: Some("Discovery"),
        duration_ms: Some(320_000),
        source: "spotify",
        artwork_url: Some("https://rewind.example/storage/artwork/aa/cover.jpg"),
        played_at: now.minus(4.minutes()),
    })
    .await?;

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
        .assert_json_path("track.track", "Digital Love")
        .assert_json_path("last_listen", json!(null));

    app.travel(5.minutes());

    app.get("/api/users/vinylfan/now-playing")
        .await
        .assert_ok()
        .assert_json_path("playing", false)
        .assert_json_path("track", json!(null))
        .assert_json_path("last_listen.artist", "Daft Punk")
        .assert_json_path("last_listen.track", "One More Time")
        .assert_json_path("last_listen.album", "Discovery")
        .assert_json_path(
            "last_listen.artwork_url",
            "https://rewind.example/storage/artwork/aa/cover.jpg",
        );

    Ok(())
}

#[laravel::test]
async fn public_stats_supports_section_filtering_and_etag_revalidation(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { username: "etagfan" }).await?;
    let now = laravel::now().timestamp();

    create!(Listen {
        user: &user,
        artist_name: "Boards of Canada",
        track_name: "Roygbiv",
        release_name: Some("Music Has the Right to Children"),
        duration_ms: Some(151_000),
        source: "spotify",
        played_at: now.minus(1.hour()),
    })
    .await?;

    // Full stats response includes an ETag and Cache-Control header.
    let initial = app.get("/api/users/etagfan/stats?range=7d").await;
    initial
        .assert_ok()
        .assert_header("cache-control", "public, max-age=30, stale-while-revalidate=60");
    let etag = initial
        .header("etag")
        .expect("stats response should include an ETag header")
        .to_owned();
    assert!(etag.starts_with('"') && etag.ends_with('"'), "unexpected ETag: {etag}");

    // Matching If-None-Match returns 304 Not Modified with empty body.
    let revalidated = app
        .get("/api/users/etagfan/stats?range=7d")
        .header("if-none-match", &etag)
        .await;
    revalidated
        .assert_status(304)
        .assert_header("etag", &etag)
        .assert_header("cache-control", "public, max-age=30, stale-while-revalidate=60");
    assert!(revalidated.text().is_empty());

    // Weak ETag (such as Cloudflare adds on compressed responses) also matches.
    app.get("/api/users/etagfan/stats?range=7d")
        .header("if-none-match", format!("W/{etag}"))
        .await
        .assert_status(304);

    // Non-matching If-None-Match returns the full 200 payload.
    app.get("/api/users/etagfan/stats?range=7d")
        .header("if-none-match", "\"stale-tag\"")
        .await
        .assert_ok()
        .assert_json_path("stats.top_artists.0.artist", "Boards of Canada");

    // ?sections= filters the payload to only the requested sections and yields a distinct ETag.
    let artists_only = app.get("/api/users/etagfan/stats?range=7d&sections=top_artists").await;
    artists_only
        .assert_ok()
        .assert_json_path("stats.range", "7d")
        .assert_json_path("stats.top_artists.0.artist", "Boards of Canada");
    let artists_body: serde_json::Value = artists_only.json();
    let stats_obj = artists_body["stats"].as_object().unwrap();
    assert!(stats_obj.contains_key("top_artists"));
    assert!(!stats_obj.contains_key("top_tracks"));
    assert!(!stats_obj.contains_key("top_albums"));
    assert!(!stats_obj.contains_key("total_listens"));
    assert_ne!(artists_only.header("etag"), Some(etag.as_str()));

    // Short aliases and combinations work too.
    let totals_and_albums = app
        .get("/api/users/etagfan/stats?range=7d&sections=totals,albums")
        .await;
    totals_and_albums
        .assert_ok()
        .assert_json_path("stats.total_listens", 1)
        .assert_json_path("stats.top_albums.0.album", "Music Has the Right to Children");
    let combo_body: serde_json::Value = totals_and_albums.json();
    let combo_obj = combo_body["stats"].as_object().unwrap();
    assert!(!combo_obj.contains_key("top_artists"));
    assert!(!combo_obj.contains_key("top_tracks"));

    // Unrecognized section names fall back cleanly to all sections.
    let fallback = app.get("/api/users/etagfan/stats?range=7d&sections=unknown").await;
    fallback.assert_ok();
    assert_eq!(fallback.header("etag"), Some(etag.as_str()));

    Ok(())
}
