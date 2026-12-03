use app::jobs::BackfillTrackLengths;
use app::models::{Listen, TrackLengthLookup, User};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

fn app_with_spotify() -> Application {
    app::testing::configure()
        .with_envs([
            ("SPOTIFY_CLIENT_ID", "test-client-id"),
            ("SPOTIFY_CLIENT_SECRET", "test-client-secret"),
        ])
        .create()
}

/// A scrobble as Last.fm exports it: no track length.
async fn scrobble(user: &User, artist: &str, release: Option<&str>, track: &str) -> laravel::Result<Listen> {
    create!(Listen::factory() {
        user,
        artist_name: artist,
        track_name: track,
        release_name: release,
        duration_ms: None::<i64>,
        source: "lastfm_import",
    })
    .await
}

/// (title, length, artist, release) rows in MusicBrainz's recording search format.
fn recordings(rows: &[(&str, Option<i64>, &str, &str)]) -> serde_json::Value {
    let recordings: Vec<_> = rows
        .iter()
        .map(|(title, length, artist, release)| {
            json!({
                "title": title,
                "length": length,
                "artist-credit": [{ "name": artist }],
                "releases": [{ "title": release }],
            })
        })
        .collect();

    json!({ "recordings": recordings })
}

async fn lengths(user: &User) -> laravel::Result<Vec<(String, Option<i64>)>> {
    Ok(Listen::query()
        .filter(Listen::user_id.eq(user.id))
        .order_by(Listen::track_name.asc())
        .get()
        .await?
        .into_iter()
        .map(|listen| (listen.track_name, listen.duration_ms))
        .collect())
}

#[laravel::test]
async fn track_lengths_come_from_one_musicbrainz_search_per_release(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    scrobble(&user, "Hovvdy", Some("Cranberry"), "1 Petal").await?;
    scrobble(&user, "Hovvdy", Some("Cranberry"), "1 Petal").await?;
    scrobble(&user, "hovvdy", Some("cranberry"), "2 Brave").await?;
    scrobble(&user, "Hovvdy", Some("Cranberry"), "3 Unknown To MusicBrainz").await?;
    create!(Listen::factory() {
        user: &user,
        artist_name: "Hovvdy",
        track_name: "4 Already Has A Length",
        release_name: Some("Cranberry"),
        duration_ms: Some(111_000),
    })
    .await?;

    let http = client::fake()
        .with(
            "musicbrainz.org/ws/2/recording*",
            recordings(&[
                ("1 Petal", Some(182_753), "Hovvdy", "Cranberry"),
                // A later, different take of the same title must not replace the first.
                ("1 Petal", Some(999_000), "Hovvdy", "Cranberry"),
                ("2 Brave", Some(182_099), "Hovvdy", "Cranberry (Deluxe Edition)"),
                ("3 Unknown To MusicBrainz", None, "Hovvdy", "Cranberry"),
                (
                    "3 Unknown To MusicBrainz",
                    Some(5_000),
                    "Hovvdy Tribute Band",
                    "Cranberry",
                ),
                ("3 Unknown To MusicBrainz", Some(6_000), "Hovvdy", "Some Other Album"),
                ("4 Already Has A Length", Some(222_000), "Hovvdy", "Cranberry"),
            ]),
        )
        .prevent_stray_requests();

    app.job(BackfillTrackLengths).await.assert_succeeded();

    assert_eq!(
        lengths(&user).await?,
        vec![
            ("1 Petal".to_owned(), Some(182_753)),
            ("1 Petal".to_owned(), Some(182_753)),
            ("2 Brave".to_owned(), Some(182_099)),
            ("3 Unknown To MusicBrainz".to_owned(), None),
            ("4 Already Has A Length".to_owned(), Some(111_000)),
        ]
    );

    let lookup = TrackLengthLookup::query().sole().await?;
    assert_eq!(lookup.source.as_deref(), Some("musicbrainz"));

    // Both spellings of the release shared one search, which names the release and asks for the whole track list.
    http.assert_sent_count(1);
    http.assert_sent(|request| {
        request.url().contains("limit=100")
            && request.url().contains("Cranberry")
            && request
                .header("user-agent")
                .is_some_and(|agent| agent.starts_with("Rewind/"))
    });

    // The release was just checked, so the track still missing a length waits a month for another try.
    app.job(BackfillTrackLengths).await.assert_succeeded();
    http.assert_sent_count(1);

    app.travel(31.days());
    app.job(BackfillTrackLengths).await.assert_succeeded();
    http.assert_sent_count(2);

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn track_lengths_fall_back_to_spotify_for_tracks_musicbrainz_does_not_know(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    scrobble(&user, "Hovvdy", Some("Taster"), "Problem").await?;
    scrobble(&user, "Hovvdy", Some("Taster"), "Meg (Remastered)").await?;
    scrobble(&user, "Hovvdy", Some("Taster"), "Not Anywhere").await?;

    let http = client::fake()
        .with(
            "musicbrainz.org/ws/2/recording*",
            recordings(&[("Problem", Some(150_000), "Hovvdy", "Taster")]),
        )
        .with(
            "accounts.spotify.com/api/token",
            json!({ "access_token": "app-token", "token_type": "Bearer", "expires_in": 3600 }),
        )
        .with(
            "api.spotify.com/v1/search*",
            json!({ "albums": { "items": [
                { "id": "wrong-album", "name": "Taster", "artists": [{ "name": "Hovvdy Tribute" }] },
                { "id": "taster-id", "name": "Taster", "artists": [{ "name": "Hovvdy" }] },
            ] } }),
        )
        .with(
            "api.spotify.com/v1/albums/taster-id/tracks*",
            json!({ "items": [
                { "name": "Problem", "duration_ms": 777_000 },
                { "name": "Meg", "duration_ms": 201_000 },
            ] }),
        )
        .prevent_stray_requests();

    app.command("rewind:backfill-track-lengths -v")
        .await
        .assert_successful()
        .assert_error_output_contains("[1/1] Hovvdy — Taster: 2/3 tracks from musicbrainz")
        .assert_error_output_contains("Looked up 1 releases (1 found, 0 missing, 0 failed) and updated 2 listens.");

    // MusicBrainz's answer stands; Spotify only fills what was still missing, matching past the "(Remastered)".
    assert_eq!(
        lengths(&user).await?,
        vec![
            ("Meg (Remastered)".to_owned(), Some(201_000)),
            ("Not Anywhere".to_owned(), None),
            ("Problem".to_owned(), Some(150_000)),
        ]
    );
    http.assert_sent_count(4);

    Ok(())
}

#[laravel::test]
async fn track_lengths_are_copied_between_listens_to_the_same_track_without_a_lookup(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;

    scrobble(&user, "Alvvays", None, "Dreams Tonite").await?;
    scrobble(&other, "Alvvays", None, "Dreams Tonite").await?;
    create!(Listen::factory() {
        user: &user,
        artist_name: "Alvvays",
        track_name: "Dreams Tonite",
        release_name: Some("Antisocialites"),
        duration_ms: Some(196_000),
        source: "spotify",
    })
    .await?;

    let http = client::fake().prevent_stray_requests();

    app.job(BackfillTrackLengths).await.assert_succeeded();

    assert_eq!(
        lengths(&user).await?,
        vec![
            ("Dreams Tonite".to_owned(), Some(196_000)),
            ("Dreams Tonite".to_owned(), Some(196_000)),
        ]
    );
    // Another user's history is theirs alone.
    assert_eq!(lengths(&other).await?, vec![("Dreams Tonite".to_owned(), None)]);
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn track_length_lookups_that_fail_are_retried_later_and_a_run_stops_after_repeated_failures(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for number in 1..=7 {
        scrobble(&user, "Artist", Some(&format!("Album {number}")), "Track").await?;
    }

    let http = client::fake().with("musicbrainz.org/*", 503).prevent_stray_requests();

    app.job(BackfillTrackLengths).await.assert_failed();

    // Five releases were tried five times each before giving up on the remaining two.
    http.assert_sent_count(25);
    app.assert_database_count("track_length_lookups", 0).await;

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn track_lengths_keep_musicbrainz_answers_while_spotify_is_rate_limited(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    scrobble(&user, "Hovvdy", Some("Taster"), "Problem").await?;
    scrobble(&user, "Hovvdy", Some("Taster"), "Meg").await?;
    for number in 1..=6 {
        scrobble(&user, "Artist", Some(&format!("Album {number}")), "Track").await?;
    }

    let http = client::fake()
        .with(
            "musicbrainz.org/ws/2/recording*Hovvdy*",
            recordings(&[("Problem", Some(150_000), "Hovvdy", "Taster")]),
        )
        .with("musicbrainz.org/ws/2/recording*", recordings(&[]))
        .with(
            "accounts.spotify.com/api/token",
            json!({ "access_token": "app-token", "token_type": "Bearer", "expires_in": 3600 }),
        )
        .with("api.spotify.com/*", 429)
        .prevent_stray_requests();

    app.command("rewind:backfill-track-lengths -v")
        .await
        .assert_successful()
        .assert_error_output_contains("Hovvdy — Taster: 1/2 tracks from musicbrainz")
        .assert_error_output_contains(
            "Looked up 7 releases (1 found, 0 missing, 0 failed, 6 skipped while Spotify was rate limited)",
        );

    let lengths = lengths(&user).await?;
    assert_eq!(
        lengths[..2],
        [("Meg".to_owned(), None), ("Problem".to_owned(), Some(150_000))]
    );
    assert!(lengths[2..].iter().all(|(_, length)| length.is_none()));
    // Nothing is recorded as checked, so a later run asks Spotify again.
    app.assert_database_count("track_length_lookups", 0).await;

    let spotify_requests = http
        .recorded()
        .into_iter()
        .filter(|(request, _)| request.url().contains("api.spotify.com"))
        .count();
    // One search, with its two retries.
    assert_eq!(
        spotify_requests, 3,
        "Spotify should be left alone once a search is rate limited"
    );

    Ok(())
}
