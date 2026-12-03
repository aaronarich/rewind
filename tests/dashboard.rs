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
