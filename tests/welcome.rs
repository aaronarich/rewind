use app::models::{Listen, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_welcome_page_renders(app: Application) {
    app.get("/").await.assert_ok();
}

#[laravel::test]
async fn the_welcome_page_previews_a_random_scrobble_from_a_public_profile_only(
    app: Application,
) -> laravel::Result<()> {
    let hidden = create!(User::factory().private_profile() { username: "hidden" }).await?;
    create!(Listen::factory() {
        user: &hidden,
        artist_name: "Private Artist",
        track_name: "Private Track",
    })
    .await?;

    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Welcome")
        .equals("sample_track", serde_json::Value::Null)
        .has_count("recent_tracks", 0);

    let public = create!(User::factory() { username: "aaron", public_profile: true }).await?;
    create!(Listen::factory() {
        user: &public,
        artist_name: "Hovvdy",
        track_name: "Petal",
        release_name: Some("Cranberry"),
        source: "lastfm_import",
    })
    .await?;

    // Run several times: the private listen has the lower id, so a seek that ignored privacy would surface it.
    for _ in 0..10 {
        app.get("/")
            .await
            .assert_ok()
            .assert_inertia()
            .equals("sample_track.username", "aaron")
            .equals("sample_track.artist", "Hovvdy")
            .equals("sample_track.track", "Petal")
            .equals("sample_track.album", "Cranberry")
            .equals("sample_track.source", "lastfm_import")
            .missing("sample_track.user_id")
            .has_count("recent_tracks", 1)
            .equals("recent_tracks.0.track", "Petal");
    }

    Ok(())
}
