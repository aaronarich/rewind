use app::console::poll_spotify;
use app::models::{Artwork, Listen, NowPlaying, SpotifyConnection, User};
use laravel::http::client;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F'];

fn app_with_spotify() -> Application {
    app::testing::configure()
        .with_envs([
            ("SPOTIFY_CLIENT_ID", "test-client-id"),
            ("SPOTIFY_CLIENT_SECRET", "test-client-secret"),
        ])
        .create()
}

async fn connect(user: &User) -> laravel::Result<SpotifyConnection> {
    create!(SpotifyConnection {
        user: user,
        access_token: "valid-token",
        refresh_token: "refresh-token",
        expires_at: laravel::now().timestamp().plus(50.minutes()),
    })
    .await
}

fn playing(name: &str, progress_ms: i64) -> serde_json::Value {
    json!({
        "is_playing": true,
        "progress_ms": progress_ms,
        "currently_playing_type": "track",
        "item": {
            "id": name,
            "name": name,
            "duration_ms": 200_000,
            "artists": [{ "name": "Hovvdy" }],
            "album": { "name": "Cranberry", "images": [] }
        }
    })
}

fn played(name: &str, played_at: &str) -> serde_json::Value {
    json!({
        "played_at": played_at,
        "track": {
            "id": name,
            "name": name,
            "duration_ms": 200_000,
            "artists": [{ "name": "Hovvdy" }],
            "album": { "name": "Cranberry", "images": [] }
        }
    })
}

#[laravel::test(app = app_with_spotify)]
async fn polling_updates_now_playing_and_records_the_finished_track_as_soon_as_it_changes(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    connect(&user).await?;

    let http = client::fake()
        .with(
            "api.spotify.com/v1/me/player/currently-playing",
            client::sequence()
                .push(playing("Petal", 20_000))
                .push(playing("Petal", 30_000))
                .push(playing("Cranberry", 1_000))
                .push(client::response().status(204).body("")),
        )
        .with(
            "api.spotify.com/v1/me/player/recently-played*",
            client::sequence()
                .push(json!({ "items": [] }))
                .push(json!({ "items": [played("Petal", "2026-12-03T10:00:00Z")] }))
                .push(json!({ "items": [played("Cranberry", "2026-12-03T10:03:20Z")] })),
        );

    // A new track: stored, and recent plays are fetched.
    poll_spotify().await?;
    let now_playing = NowPlaying::active_for(user.id).await?.expect("Petal should be playing");
    assert_eq!(now_playing.track_name, "Petal");
    // Twenty seconds in already, so it started twenty seconds ago rather than when it was first seen.
    let age = laravel::now().timestamp().as_second() - now_playing.started_at.as_second();
    assert!((19..=21).contains(&age), "started {age}s ago");
    http.assert_sent_count(2);

    // Ten seconds on, the same track: one request, and nothing new to store.
    app.travel(10.seconds());
    poll_spotify().await?;
    let unchanged = NowPlaying::active_for(user.id)
        .await?
        .expect("Petal should still be playing");
    assert_eq!(unchanged.updated_at, now_playing.updated_at);
    http.assert_sent_count(3);
    assert_eq!(Listen::query().count().await?, 0);

    // The next track starts: Petal is recorded right away instead of at the next scheduled sync.
    app.travel(10.seconds());
    poll_spotify().await?;
    assert_eq!(NowPlaying::active_for(user.id).await?.unwrap().track_name, "Cranberry");
    assert_eq!(Listen::query().count().await?, 1);
    http.assert_sent_count(5);

    // Playback stops: now playing clears and the last track is recorded.
    app.travel(10.seconds());
    poll_spotify().await?;
    assert!(NowPlaying::active_for(user.id).await?.is_none());
    assert_eq!(Listen::query().count().await?, 2);
    http.assert_sent_count(7);

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn polling_fetches_recent_plays_every_two_minutes_even_when_nothing_changes(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    connect(&user).await?;

    let http = client::fake()
        .with(
            "api.spotify.com/v1/me/player/currently-playing",
            client::response().status(204).body(""),
        )
        .with("api.spotify.com/v1/me/player/recently-played*", json!({ "items": [] }));

    poll_spotify().await?;
    http.assert_sent_count(2);

    app.travel(10.seconds());
    poll_spotify().await?;
    http.assert_sent_count(3);

    app.travel(2.minutes());
    poll_spotify().await?;
    http.assert_sent_count(5);

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn polling_pauses_after_a_rate_limit_and_skips_connections_that_need_reauth(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let connection = connect(&user).await?;

    let http = client::fake().with(
        "api.spotify.com/v1/me/player/currently-playing",
        client::response().status(429).body(""),
    );

    poll_spotify().await?;
    http.assert_sent_count(1);

    // Still inside the pause: Spotify is left alone, and the rate limit is not shown to the user as a sync error.
    app.travel(30.seconds());
    poll_spotify().await?;
    http.assert_sent_count(1);
    assert!(
        SpotifyConnection::find(connection.id)
            .await?
            .unwrap()
            .last_error
            .is_none()
    );

    app.travel(2.minutes());
    poll_spotify().await?;
    http.assert_sent_count(2);

    let mut connection = SpotifyConnection::find(connection.id).await?.unwrap();
    laravel::model::update!(connection { needs_reauth: true }).await?;

    app.travel(3.minutes());
    poll_spotify().await?;
    http.assert_sent_count(2);

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn polling_mirrors_now_playing_artwork_once_and_reuses_it_for_recorded_listens(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    connect(&user).await?;

    let album = json!({
        "name": "Cranberry",
        "images": [
            { "url": "https://i.scdn.co/image/ab67616d0000b27399999999", "width": 640, "height": 640 },
            { "url": "https://i.scdn.co/image/ab67616d00001e0299999999", "width": 300, "height": 300 }
        ]
    });

    let http = client::fake()
        .with(
            "api.spotify.com/v1/me/player/currently-playing",
            client::sequence()
                .push(json!({
                    "is_playing": true,
                    "progress_ms": 15_000,
                    "currently_playing_type": "track",
                    "item": {
                        "id": "petal",
                        "name": "Petal",
                        "duration_ms": 200_000,
                        "artists": [{ "name": "Hovvdy" }],
                        "album": album
                    }
                }))
                .push(json!({
                    "is_playing": true,
                    "progress_ms": 25_000,
                    "currently_playing_type": "track",
                    "item": {
                        "id": "petal",
                        "name": "Petal",
                        "duration_ms": 200_000,
                        "artists": [{ "name": "Hovvdy" }],
                        "album": album
                    }
                }))
                .push(client::response().status(204).body("")),
        )
        .with(
            "api.spotify.com/v1/me/player/recently-played*",
            client::sequence().push(json!({ "items": [] })).push(json!({
                "items": [{
                    "played_at": "2026-12-03T10:00:00Z",
                    "track": {
                        "id": "petal",
                        "name": "Petal",
                        "duration_ms": 200_000,
                        "artists": [{ "name": "Hovvdy" }],
                        "album": album
                    }
                }]
            })),
        )
        .with(
            "i.scdn.co/image/ab67616d00001e0299999999",
            client::response().body(JPEG),
        )
        .prevent_stray_requests();

    // First poll mirrors the 300px cover and stores its local URL on now_playing.
    poll_spotify().await?;
    let key = Artwork::key_for("Hovvdy", "Cranberry");
    let path = format!("artwork/{}/{key}.jpg", &key[..2]);
    disk.assert_contents(&path, JPEG).await;
    let local_url = storage::disk("public")?.url(&path).await?;
    assert_eq!(
        NowPlaying::active_for(user.id).await?.unwrap().artwork_url.as_deref(),
        Some(local_url.as_str())
    );

    // Same track on next tick: no extra download.
    app.travel(10.seconds());
    poll_spotify().await?;

    // Playback stops and the finished listen is recorded using the already-cached local URL.
    app.travel(10.seconds());
    poll_spotify().await?;
    let listen = Listen::query().sole().await?;
    assert_eq!(listen.artwork_url.as_deref(), Some(local_url.as_str()));

    let image_requests = http
        .recorded()
        .into_iter()
        .filter(|(request, _)| request.url().contains("i.scdn.co"))
        .count();
    assert_eq!(image_requests, 1);

    Ok(())
}
