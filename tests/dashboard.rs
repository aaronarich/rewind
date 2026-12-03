use app::models::{Listen, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};

#[laravel::test]
async fn dashboard_shows_at_most_ten_most_recent_tracks(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let base = laravel::now().timestamp();

    for i in 1..=15 {
        create!(Listen {
            user_id: user.id,
            artist_name: format!("Artist {i}"),
            track_name: format!("Track {i}"),
            source: "spotify",
            played_at: base.minus((16 - i).minutes()),
            ..
        })
        .await?;
    }

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard")
        .has_count("recent", 10)
        .equals("recent.0.track_name", "Track 15")
        .equals("recent.9.track_name", "Track 6");

    Ok(())
}
