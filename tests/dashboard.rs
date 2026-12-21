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

#[laravel::test]
async fn dashboard_counts_every_play_whatever_the_range(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let now = laravel::now().timestamp();

    for days_ago in [1, 400, 800] {
        create!(Listen {
            user_id: user.id,
            artist_name: "Radiohead",
            track_name: format!("Track {days_ago}"),
            source: "spotify",
            played_at: now.minus((days_ago * 24).hours()),
            ..
        })
        .await?;
    }

    app.get("/dashboard?range=7d")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("stats.total_listens", 1)
        .equals("lifetime_listens", 3);

    Ok(())
}

#[laravel::test]
async fn dashboard_ranks_the_top_eight_albums_with_their_artwork(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let base = laravel::now().timestamp();
    let mut minute = 0;

    // Album N gets N plays, so Album 9 is the most played and Album 1 falls outside the top eight.
    for album in 1..=9 {
        for play in 1..=album {
            minute += 1;
            create!(Listen {
                user_id: user.id,
                artist_name: format!("Artist {album}"),
                track_name: format!("Track {play}"),
                release_name: Some(format!("Album {album}")),
                artwork_url: Some(format!("https://rewind.test/storage/artwork/{album}.jpg")),
                source: "lastfm_import",
                played_at: base.minus(minute.minutes()),
                ..
            })
            .await?;
        }
    }

    for play in 1..=20 {
        create!(Listen {
            user_id: user.id,
            artist_name: "Loose Singles",
            track_name: format!("Single {play}"),
            source: "spotify",
            played_at: base.minus((minute + play).minutes()),
            ..
        })
        .await?;
    }

    app.get("/dashboard?range=all")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard")
        .has_count("stats.top_artists", 10)
        .has_count("stats.top_tracks", 10)
        .has_count("stats.top_albums", 8)
        .equals("stats.top_albums.0.release_name", "Album 9")
        .equals("stats.top_albums.0.artist_name", "Artist 9")
        .equals("stats.top_albums.0.plays", 9)
        .equals(
            "stats.top_albums.0.artwork_url",
            "https://rewind.test/storage/artwork/9.jpg",
        )
        .equals("stats.top_albums.7.release_name", "Album 2");

    Ok(())
}

#[laravel::test]
async fn dashboard_merges_case_variants_in_stats(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let base = laravel::now().timestamp();

    for (i, (artist, track, release)) in [
        ("Pedro the Lion", "Options", "Control"),
        ("Pedro the Lion", "Options", "Control"),
        ("Pedro The Lion", "options", "control"),
    ]
    .into_iter()
    .enumerate()
    {
        create!(Listen {
            user_id: user.id,
            artist_name: artist,
            track_name: track,
            release_name: Some(release.to_owned()),
            source: "spotify",
            played_at: base.minus((i as i64 + 1).minutes()),
            ..
        })
        .await?;
    }

    for range in ["30d", "all"] {
        app.get(format!("/dashboard?range={range}"))
            .acting_as(&user)
            .await
            .assert_ok()
            .assert_inertia()
            .component("Dashboard")
            .equals("stats.total_listens", 3)
            .equals("stats.unique_artists", 1)
            .equals("stats.unique_tracks", 1)
            .has_count("stats.top_artists", 1)
            .equals("stats.top_artists.0.artist_name", "Pedro the Lion")
            .equals("stats.top_artists.0.plays", 3)
            .has_count("stats.top_tracks", 1)
            .equals("stats.top_tracks.0.plays", 3)
            .has_count("stats.top_albums", 1)
            .equals("stats.top_albums.0.plays", 3);
    }

    Ok(())
}

#[laravel::test]
async fn dashboard_filters_top_charts_to_365_days(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let now = laravel::now().timestamp();

    create!(Listen {
        user_id: user.id,
        artist_name: "Recent Artist",
        track_name: "Recent Track",
        release_name: Some("Recent Album".to_owned()),
        source: "spotify",
        played_at: now.minus(200.days()),
        ..
    })
    .await?;

    create!(Listen {
        user_id: user.id,
        artist_name: "Older Artist",
        track_name: "Older Track",
        release_name: Some("Older Album".to_owned()),
        source: "lastfm_import",
        played_at: now.minus(400.days()),
        ..
    })
    .await?;

    app.get("/dashboard?range=365d")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard")
        .equals("range", "365d")
        .equals("stats.range", "365d")
        .equals("stats.total_listens", 1)
        .has_count("stats.top_artists", 1)
        .equals("stats.top_artists.0.artist_name", "Recent Artist")
        .has_count("stats.top_tracks", 1)
        .equals("stats.top_tracks.0.track_name", "Recent Track")
        .has_count("stats.top_albums", 1)
        .equals("stats.top_albums.0.release_name", "Recent Album");

    Ok(())
}
