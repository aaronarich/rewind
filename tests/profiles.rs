use app::models::{Listen, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};

#[laravel::test]
async fn public_profile_shows_stats_and_recent_listens_to_guests(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() {
        name: "Aaron",
        username: "aaron",
        public_profile: true,
    })
    .await?;
    let now = laravel::now().timestamp();

    for play in 1..=12 {
        create!(Listen {
            user_id: user.id,
            artist_name: "Hovvdy",
            track_name: format!("Track {play}"),
            release_name: Some("Cranberry".to_owned()),
            artwork_url: Some("https://rewind.test/storage/artwork/cranberry.jpg".to_owned()),
            isrc: Some("USABC1234567".to_owned()),
            source: "spotify",
            played_at: now.minus(play.minutes()),
            ..
        })
        .await?;
    }
    create!(Listen {
        user_id: user.id,
        artist_name: "Low",
        track_name: "Lullaby",
        source: "lastfm_import",
        played_at: now.minus(400.days()),
        ..
    })
    .await?;

    // Usernames are matched case-insensitively, like the public API.
    app.get("/user/AARON?range=7d")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profile")
        .equals("profile.username", "aaron")
        .equals("profile.name", "Aaron")
        .equals("profile.total_listens", 13)
        .has("profile.scrobbling_since")
        .missing("profile.email")
        .equals("range", "7d")
        .equals("stats.total_listens", 12)
        .equals("stats.top_albums.0.release_name", "Cranberry")
        .has_count("recent", 10)
        .equals("recent.0.track_name", "Track 1")
        .missing("recent.0.isrc")
        .missing("recent.0.user_id");

    Ok(())
}

#[laravel::test]
async fn private_and_unknown_profiles_are_not_found(app: Application) -> laravel::Result<()> {
    create!(User::factory().private_profile() { username: "hidden" }).await?;

    app.get("/user/hidden").await.assert_not_found();
    app.get("/user/nobody").await.assert_not_found();

    Ok(())
}
