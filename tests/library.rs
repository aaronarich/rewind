use app::models::{Listen, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

async fn listen(user: &User, artist: &str, track: &str, release: Option<&str>, played_at: &str) -> laravel::Result<()> {
    create!(Listen {
        user_id: user.id,
        artist_name: artist,
        track_name: track,
        release_name: release.map(str::to_owned),
        duration_ms: Some(200_000),
        source: "spotify",
        played_at: played_at.parse::<Timestamp>()?,
        ..
    })
    .await?;

    Ok(())
}

async fn library_owner() -> laravel::Result<User> {
    let user = create!(User::factory() {
        username: "aaron",
        public_profile: true,
    })
    .await?;

    listen(
        &user,
        "AC/DC",
        "Thunderstruck",
        Some("The Razors Edge"),
        "2023-05-01T12:00:00Z",
    )
    .await?;
    listen(
        &user,
        "AC/DC",
        "Thunderstruck",
        Some("The Razors Edge"),
        "2024-07-04T12:00:00Z",
    )
    .await?;
    listen(
        &user,
        "AC/DC",
        "Moneytalks",
        Some("The Razors Edge"),
        "2024-07-04T12:05:00Z",
    )
    .await?;
    listen(
        &user,
        "AC/DC",
        "Back in Black",
        Some("Back in Black"),
        "2024-07-05T03:30:00Z",
    )
    .await?;
    listen(&user, "Low", "Lullaby", None, "2024-07-04T13:00:00Z").await?;

    Ok(user)
}

#[laravel::test]
async fn artist_page_lists_the_tracks_and_albums_played(app: Application) -> laravel::Result<()> {
    library_owner().await?;

    app.get("/user/aaron/artist?name=AC%2FDC")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Artist")
        .equals("owner.username", "aaron")
        .equals("artist", "AC/DC")
        .equals("year", serde_json::Value::Null)
        .equals("report.summary.plays", 4)
        .equals("report.summary.tracks", 3)
        .equals("report.summary.albums", 2)
        .equals("report.summary.listening_ms", 800_000)
        .equals("report.tracks.0.track_name", "Thunderstruck")
        .equals("report.tracks.0.plays", 2)
        .has_count("report.albums", 2)
        .equals("report.albums.0.release_name", "The Razors Edge")
        .equals("report.albums.0.plays", 3)
        .equals("report.years.0.year", "2023")
        .equals("report.years.1.plays", 3)
        .has_count("report.recent", 4)
        .equals("report.recent.0.track_name", "Back in Black")
        .missing("report.recent.0.user_id");

    Ok(())
}

#[laravel::test]
async fn artist_page_filters_tracks_albums_and_summary_by_year(app: Application) -> laravel::Result<()> {
    library_owner().await?;

    app.get("/user/aaron/artist?name=AC%2FDC&year=2023")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Artist")
        .equals("artist", "AC/DC")
        .equals("year", 2023)
        .equals("report.summary.plays", 1)
        .equals("report.summary.tracks", 1)
        .equals("report.summary.albums", 1)
        .equals("report.summary.listening_ms", 200_000)
        .has_count("report.tracks", 1)
        .equals("report.tracks.0.track_name", "Thunderstruck")
        .equals("report.tracks.0.plays", 1)
        .has_count("report.albums", 1)
        .equals("report.albums.0.release_name", "The Razors Edge")
        .equals("report.albums.0.plays", 1)
        .has_count("report.recent", 1)
        .has_count("report.years", 2)
        .equals("report.years.0.year", "2023")
        .equals("report.years.1.year", "2024");

    app.get("/user/aaron/artist?name=AC%2FDC&year=2024")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Artist")
        .equals("year", 2024)
        .equals("report.summary.plays", 3)
        .equals("report.summary.tracks", 3)
        .equals("report.summary.albums", 2)
        .equals("report.summary.listening_ms", 600_000)
        .has_count("report.tracks", 3)
        .has_count("report.albums", 2)
        .equals("report.albums.0.release_name", "The Razors Edge")
        .equals("report.albums.0.plays", 2)
        .equals("report.albums.1.release_name", "Back in Black")
        .equals("report.albums.1.plays", 1)
        .has_count("report.recent", 3)
        .has_count("report.years", 2);

    // An unplayed year falls back to the full all-time artist report.
    app.get("/user/aaron/artist?name=AC%2FDC&year=2022")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Artist")
        .equals("year", serde_json::Value::Null)
        .equals("report.summary.plays", 4)
        .has_count("report.years", 2);

    Ok(())
}

#[laravel::test]
async fn album_page_counts_plays_per_track(app: Application) -> laravel::Result<()> {
    library_owner().await?;

    app.get("/user/aaron/album?artist=AC%2FDC&name=The%20Razors%20Edge")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Album")
        .equals("album", "The Razors Edge")
        .equals("report.summary.plays", 3)
        .equals("report.summary.tracks", 2)
        .has_count("report.tracks", 2)
        .equals("report.tracks.0.track_name", "Thunderstruck")
        .equals("report.tracks.1.plays", 1)
        .has_count("report.recent", 3);

    Ok(())
}

#[laravel::test]
async fn track_page_lists_every_play(app: Application) -> laravel::Result<()> {
    library_owner().await?;

    app.get("/user/aaron/track?artist=AC%2FDC&name=Thunderstruck")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Track")
        .equals("track", "Thunderstruck")
        .equals("report.summary.plays", 2)
        .equals("report.summary.duration_ms", 200_000)
        .equals("report.albums.0.release_name", "The Razors Edge")
        .has_count("report.years", 2)
        .has_count("report.recent", 2);

    Ok(())
}

#[laravel::test]
async fn library_pages_merge_case_variants_and_display_most_played_casing(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() {
        username: "aaron",
        public_profile: true,
    })
    .await?;

    listen(
        &user,
        "Pedro the Lion",
        "Options",
        Some("Control"),
        "2023-05-01T12:00:00Z",
    )
    .await?;
    listen(
        &user,
        "Pedro the Lion",
        "Options",
        Some("Control"),
        "2024-06-01T12:00:00Z",
    )
    .await?;
    listen(
        &user,
        "Pedro The Lion",
        "options",
        Some("control"),
        "2026-12-04T15:55:00Z",
    )
    .await?;

    app.get("/user/aaron/artist?name=Pedro%20The%20Lion")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Artist")
        .equals("artist", "Pedro the Lion")
        .equals("report.summary.plays", 3)
        .equals("report.summary.tracks", 1)
        .equals("report.summary.albums", 1)
        .has_count("report.tracks", 1)
        .equals("report.tracks.0.plays", 3)
        .has_count("report.albums", 1)
        .equals("report.albums.0.artist_name", "Pedro the Lion")
        .equals("report.albums.0.plays", 3)
        .has_count("report.recent", 3);

    app.get("/user/aaron/album?artist=pedro%20the%20lion&name=control")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Album")
        .equals("artist", "Pedro the Lion")
        .equals("album", "Control")
        .equals("report.summary.plays", 3)
        .equals("report.summary.tracks", 1)
        .has_count("report.tracks", 1)
        .equals("report.tracks.0.plays", 3);

    app.get("/user/aaron/track?artist=PEDRO%20THE%20LION&name=OPTIONS")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Track")
        .equals("artist", "Pedro the Lion")
        .equals("track", "Options")
        .equals("report.summary.plays", 3)
        .equals("report.summary.albums", 1)
        .has_count("report.albums", 1)
        .equals("report.albums.0.plays", 3);

    Ok(())
}

#[laravel::test]
async fn library_pages_are_not_found_for_music_never_played(app: Application) -> laravel::Result<()> {
    library_owner().await?;

    app.get("/user/aaron/artist?name=Nobody").await.assert_not_found();
    app.get("/user/aaron/artist").await.assert_not_found();
    app.get("/user/aaron/album?artist=Low&name=Missing")
        .await
        .assert_not_found();
    app.get("/user/aaron/track?artist=Low&name=Missing")
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_private_library_is_visible_only_to_its_owner(app: Application) -> laravel::Result<()> {
    let owner = create!(User::factory().private_profile() { username: "hidden" }).await?;
    let stranger = User::factory().create().await?;
    listen(&owner, "Low", "Lullaby", None, "2024-07-04T13:00:00Z").await?;

    app.get("/user/hidden/artist?name=Low").await.assert_not_found();
    app.get("/user/hidden/artist?name=Low")
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.get("/user/hidden/artist?name=Low")
        .acting_as(&owner)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn history_filters_by_year_month_and_day(app: Application) -> laravel::Result<()> {
    let user = library_owner().await?;

    app.get("/history?year=2024")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("total", 4)
        .equals("period.year", 2024);

    app.get("/history?year=2023&month=5")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("total", 1)
        .equals("period.month", 5);

    app.get("/history?year=2024&month=7&day=4")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("total", 3);

    app.get("/history?year=2024&month=7&day=4&q=money")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("total", 1)
        .equals("listens.0.track_name", "Moneytalks");

    Ok(())
}

#[laravel::test]
async fn history_days_follow_the_viewers_time_zone(app: Application) -> laravel::Result<()> {
    let user = library_owner().await?;

    // 03:30 UTC on 5 July is still the evening of 4 July in New York.
    app.get("/history?year=2024&month=7&day=4&tz=America%2FNew_York")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("total", 4);

    app.get("/history?year=2024&month=7&day=5&tz=America%2FNew_York")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("total", 0);

    Ok(())
}

#[laravel::test]
async fn history_ignores_dates_that_do_not_exist(app: Application) -> laravel::Result<()> {
    let user = library_owner().await?;

    app.get("/history?year=2024&month=2&day=31")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("total", 5)
        .equals("period", serde_json::Value::Null);

    app.get("/history?month=7&day=4")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("total", 5);

    Ok(())
}
