use app::console::import_spotify::{SpotifyExtendedEntry, import_spotify_entries};
use app::jobs::SyncSpotifyConnection;
use app::models::{Artwork, Listen, NowPlaying, NowPlayingTrack, SpotifyConnection, User};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::{queue, storage};

const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F'];

fn app_with_spotify() -> Application {
    app::testing::configure()
        .with_envs([
            ("SPOTIFY_CLIENT_ID", "test-client-id"),
            ("SPOTIFY_CLIENT_SECRET", "test-client-secret"),
        ])
        .create()
}

#[laravel::test(app = app_with_spotify)]
async fn spotify_sync_job_refreshes_expired_token_records_primary_artist_and_uses_progress_ttl(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let user = User::factory().create().await?;

    let connection = create!(SpotifyConnection {
        user: &user,
        spotify_user_id: Some("spotify-u1"),
        display_name: Some("Aaron"),
        access_token: "stale-access-token",
        refresh_token: "valid-refresh-token",
        expires_at: laravel::now().timestamp().minus(5.minutes()),
    })
    .await?;

    let http = client::fake()
        .with(
            "accounts.spotify.com/api/token",
            json!({
                "access_token": "fresh-access-token",
                "refresh_token": "rotated-refresh-token",
                "expires_in": 3600,
                "token_type": "Bearer"
            }),
        )
        .with(
            "api.spotify.com/v1/me/player/recently-played*",
            json!({
                "cursors": { "after": "1796148005000" },
                "items": [
                    {
                        "played_at": "2026-12-01T18:00:00Z",
                        "track": {
                            "id": "track-1",
                            "name": "Everything In Its Right Place",
                            "duration_ms": 251_000,
                            "artists": [
                                { "name": "Radiohead" },
                                { "name": "Featured Guest" }
                            ],
                            "album": {
                                "name": "Kid A",
                                "images": [{ "url": "https://img.example/kida.jpg" }]
                            },
                            "external_ids": { "isrc": "GBAYE0000602" }
                        }
                    }
                ]
            }),
        )
        .with("img.example/kida.jpg", client::response().body(JPEG))
        .with(
            "api.spotify.com/v1/me/player/currently-playing",
            json!({
                "is_playing": true,
                "progress_ms": 240_000,
                "currently_playing_type": "track",
                "item": {
                    "id": "track-2",
                    "name": "Idioteque",
                    "duration_ms": 300_000,
                    "artists": [{ "name": "Radiohead" }],
                    "album": { "name": "Kid A", "images": [] }
                }
            }),
        );

    app.job(SyncSpotifyConnection {
        connection_id: connection.id,
    })
    .await
    .assert_succeeded();

    // Token refresh + recently-played + mirrored cover download + currently-playing = 4 requests.
    http.assert_sent_count(4);

    let updated = SpotifyConnection::find_or_fail(connection.id).await?;
    assert_eq!(updated.access_token.as_str(), "fresh-access-token");
    assert_eq!(updated.refresh_token.as_str(), "rotated-refresh-token");
    // cursors.after (1796148005000) is strictly greater than played_at (1796148000000).
    assert_eq!(updated.last_cursor_ms, Some(1_796_148_005_000));
    assert!(updated.last_synced_at.is_some());
    assert!(!updated.needs_reauth);
    assert!(updated.last_error.is_none());

    let key = Artwork::key_for("Radiohead", "Kid A");
    let expected_path = format!("artwork/{}/{key}.jpg", &key[..2]);
    disk.assert_contents(&expected_path, JPEG).await;
    let expected_url = storage::disk("public")?.url(&expected_path).await?;

    let listens = Listen::query().filter(Listen::user_id.eq(user.id)).get().await?;
    assert_eq!(listens.len(), 1);
    assert_eq!(listens[0].artist_name, "Radiohead");
    assert_eq!(listens[0].track_name, "Everything In Its Right Place");
    assert_eq!(listens[0].isrc.as_deref(), Some("GBAYE0000602"));
    assert_eq!(listens[0].artwork_url.as_deref(), Some(expected_url.as_str()));

    // A second sync must pass the saved cursor in the `after` query parameter and reuse the cached cover.
    app.job(SyncSpotifyConnection {
        connection_id: connection.id,
    })
    .await
    .assert_succeeded();

    http.assert_sent(|request| {
        request.url().contains("recently-played") && request.url().contains("after=1796148005000")
    });
    let cover_downloads = http
        .recorded()
        .into_iter()
        .filter(|(request, _)| request.url().contains("img.example/kida.jpg"))
        .count();
    assert_eq!(cover_downloads, 1, "cached artwork should not be downloaded twice");

    // Remaining track time is 60s (300s - 240s), so it expires after 2 minutes.
    let active = NowPlaying::active_for(user.id)
        .await?
        .expect("currently playing track should be saved");
    assert_eq!(active.track_name, "Idioteque");
    assert_eq!(active.artwork_url.as_deref(), Some(expected_url.as_str()));

    app.travel(2.minutes());
    assert!(NowPlaying::active_for(user.id).await?.is_none());

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn spotify_sync_marks_revoked_grant_as_needs_reauth_and_stops_retrying(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let connection = create!(SpotifyConnection {
        user: &user,
        access_token: "expired",
        refresh_token: "revoked-refresh",
        expires_at: laravel::now().timestamp().minus(10.minutes()),
        last_cursor_ms: Some(1_796_000_000_000),
    })
    .await?;

    let http = client::fake().with(
        "accounts.spotify.com/api/token",
        client::response()
            .status(400)
            .json(json!({ "error": "invalid_grant", "secret_leak": "DO_NOT_PERSIST" })),
    );

    app.job(SyncSpotifyConnection {
        connection_id: connection.id,
    })
    .await
    .assert_failed();

    let updated = SpotifyConnection::find_or_fail(connection.id).await?;
    assert!(updated.needs_reauth);
    assert_eq!(updated.last_cursor_ms, Some(1_796_000_000_000));
    let last_error = updated.last_error.as_deref().unwrap_or_default();
    assert!(last_error.contains("expired"));
    assert!(!last_error.contains("DO_NOT_PERSIST"));

    // Subsequent sync skips immediately without hitting Spotify again.
    app.job(SyncSpotifyConnection {
        connection_id: connection.id,
    })
    .await
    .assert_succeeded();

    http.assert_sent_count(1);

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn spotify_sync_clears_spotify_now_playing_on_204_without_touching_listenbrainz(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let connection = create!(SpotifyConnection {
        user: &user,
        access_token: "valid-token",
        refresh_token: "refresh-token",
        expires_at: laravel::now().timestamp().plus(30.minutes()),
        last_cursor_ms: Some(1_796_000_000_000),
    })
    .await?;

    NowPlaying::set_for(
        user.id,
        NowPlayingTrack {
            artist_name: "Old Spotify".to_owned(),
            track_name: "Paused Track".to_owned(),
            release_name: None,
            duration_ms: Some(300_000),
            source: "spotify".to_owned(),
            artwork_url: None,
        },
    )
    .await?;

    let http = client::fake()
        .with("api.spotify.com/v1/me/player/recently-played*", json!({ "items": [] }))
        .with("api.spotify.com/v1/me/player/currently-playing", 204);

    app.job(SyncSpotifyConnection {
        connection_id: connection.id,
    })
    .await
    .assert_succeeded();

    assert!(NowPlaying::active_for(user.id).await?.is_none());
    http.assert_sent_count(2);

    // A ListenBrainz now-playing entry should NOT be cleared by Spotify's 204.
    NowPlaying::set_for(
        user.id,
        NowPlayingTrack {
            artist_name: "Bandcamp Artist".to_owned(),
            track_name: "Web Track".to_owned(),
            release_name: None,
            duration_ms: Some(300_000),
            source: "Web Scrobbler".to_owned(),
            artwork_url: None,
        },
    )
    .await?;

    app.job(SyncSpotifyConnection {
        connection_id: connection.id,
    })
    .await
    .assert_succeeded();

    assert_eq!(
        NowPlaying::active_for(user.id)
            .await?
            .expect("ListenBrainz now-playing should remain")
            .source,
        "Web Scrobbler"
    );

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn spotify_oauth_callback_validates_state_saves_connection_and_queues_sync(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let queue = queue::fake();

    // Start OAuth flow to seed CSRF state in session.
    let start = app.get("/connections/spotify/redirect").acting_as(&user).await;
    start.assert_redirect();

    let location = start
        .header("location")
        .expect("redirect should include Location header")
        .to_owned();
    let state = location
        .split("state=")
        .nth(1)
        .expect("redirect URL should include state");
    assert!(!state.is_empty());

    // Mismatched state is rejected without saving a connection.
    app.get("/connections/spotify/callback?code=abc&state=wrong-state")
        .acting_as(&user)
        .with_cookies_from(&start)
        .await
        .assert_redirect_to("/settings");
    assert!(
        SpotifyConnection::first_where(SpotifyConnection::user_id.eq(user.id))
            .await?
            .is_none()
    );

    // Re-initiate flow and complete happy path.
    let start = app.get("/connections/spotify/redirect").acting_as(&user).await;
    let state = start
        .header("location")
        .unwrap()
        .split("state=")
        .nth(1)
        .unwrap()
        .to_owned();

    let _http = client::fake()
        .with(
            "accounts.spotify.com/api/token",
            json!({
                "access_token": "oauth-access",
                "refresh_token": "oauth-refresh",
                "expires_in": 3600
            }),
        )
        .with(
            "api.spotify.com/v1/me",
            json!({ "id": "sp-42", "display_name": "Aaron Spotify" }),
        );

    app.get(format!("/connections/spotify/callback?code=good-code&state={state}"))
        .acting_as(&user)
        .with_cookies_from(&start)
        .await
        .assert_redirect_to("/settings");

    let saved = SpotifyConnection::first_where(SpotifyConnection::user_id.eq(user.id))
        .await?
        .expect("Spotify connection should be created");
    assert_eq!(saved.display_name.as_deref(), Some("Aaron Spotify"));
    assert_eq!(saved.access_token.as_str(), "oauth-access");
    assert!(!saved.needs_reauth);

    queue.assert_pushed_where::<SyncSpotifyConnection>(|job| job.connection_id == saved.id);

    Ok(())
}

#[laravel::test]
async fn import_spotify_entries_filters_short_plays_podcasts_and_deduplicates(
    _app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let entries = vec![
        SpotifyExtendedEntry {
            ts: "2026-11-20T12:00:00Z".to_owned(),
            ms_played: 240_000,
            master_metadata_track_name: Some("Paranoid Android".to_owned()),
            master_metadata_album_artist_name: Some("Radiohead".to_owned()),
            master_metadata_album_album_name: Some("OK Computer".to_owned()),
            spotify_track_uri: Some("spotify:track:6LgJvl0Xdtc73RJ1mmpotq".to_owned()),
        },
        // Too short (<30s) — skipped
        SpotifyExtendedEntry {
            ts: "2026-11-20T12:05:00Z".to_owned(),
            ms_played: 10_000,
            master_metadata_track_name: Some("Skipped Track".to_owned()),
            master_metadata_album_artist_name: Some("Artist".to_owned()),
            master_metadata_album_album_name: None,
            spotify_track_uri: None,
        },
        // Podcast / null track metadata — skipped
        SpotifyExtendedEntry {
            ts: "2026-11-20T12:10:00Z".to_owned(),
            ms_played: 900_000,
            master_metadata_track_name: None,
            master_metadata_album_artist_name: None,
            master_metadata_album_album_name: None,
            spotify_track_uri: None,
        },
    ];

    let first = import_spotify_entries(user.id, entries, 30_000).await?;
    assert_eq!(first.recorded, 1);
    assert_eq!(first.skipped, 2);

    // Re-importing the same track skips cleanly via dedup.
    let second = import_spotify_entries(
        user.id,
        vec![SpotifyExtendedEntry {
            ts: "2026-11-20T12:00:00Z".to_owned(),
            ms_played: 240_000,
            master_metadata_track_name: Some("Paranoid Android".to_owned()),
            master_metadata_album_artist_name: Some("Radiohead".to_owned()),
            master_metadata_album_album_name: Some("OK Computer".to_owned()),
            spotify_track_uri: Some("spotify:track:6LgJvl0Xdtc73RJ1mmpotq".to_owned()),
        }],
        30_000,
    )
    .await?;
    assert_eq!(second.recorded, 0);
    assert_eq!(second.skipped, 1);

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn spotify_sync_does_not_mark_needs_reauth_on_invalid_client(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let connection = create!(SpotifyConnection {
        user: &user,
        access_token: "expired",
        refresh_token: "still-valid-refresh",
        expires_at: laravel::now().timestamp().minus(10.minutes()),
    })
    .await?;

    let _http = client::fake().with(
        "accounts.spotify.com/api/token",
        client::response()
            .status(400)
            .json(json!({ "error": "invalid_client", "error_description": "Invalid client secret" })),
    );

    app.job(SyncSpotifyConnection {
        connection_id: connection.id,
    })
    .await
    .assert_failed();

    let updated = SpotifyConnection::find_or_fail(connection.id).await?;
    assert!(
        !updated.needs_reauth,
        "misconfigured client secret must not disable user connections"
    );
    assert!(
        updated
            .last_error
            .as_deref()
            .unwrap_or_default()
            .contains("invalid_client")
    );

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn spotify_sync_preserves_now_playing_on_empty_401_or_429_and_clears_on_podcast_episode(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let connection = create!(SpotifyConnection {
        user: &user,
        access_token: "valid-token",
        refresh_token: "refresh-token",
        expires_at: laravel::now().timestamp().plus(30.minutes()),
    })
    .await?;

    NowPlaying::set_for(
        user.id,
        NowPlayingTrack {
            artist_name: "Radiohead".to_owned(),
            track_name: "Airbag".to_owned(),
            release_name: None,
            duration_ms: Some(284_000),
            source: "spotify".to_owned(),
            artwork_url: None,
        },
    )
    .await?;

    let _http = client::fake()
        .with("api.spotify.com/v1/me/player/recently-played*", json!({ "items": [] }))
        .with(
            "api.spotify.com/v1/me/player/currently-playing",
            client::sequence()
                .push(client::response().status(401).body(""))
                .push(client::response().status(429).body(""))
                .push(json!({
                    "is_playing": true,
                    "progress_ms": 120_000,
                    "currently_playing_type": "episode",
                    "item": {
                        "id": "ep-1",
                        "name": "A Podcast Episode"
                    }
                })),
        );

    // Empty-body 401 on currently-playing must not clear existing Spotify now_playing.
    app.job(SyncSpotifyConnection {
        connection_id: connection.id,
    })
    .await
    .assert_succeeded();
    assert_eq!(
        NowPlaying::active_for(user.id)
            .await?
            .expect("empty 401 should not clear now_playing")
            .track_name,
        "Airbag"
    );

    // Empty-body 429 on currently-playing must not clear existing Spotify now_playing.
    app.job(SyncSpotifyConnection {
        connection_id: connection.id,
    })
    .await
    .assert_succeeded();
    assert_eq!(
        NowPlaying::active_for(user.id)
            .await?
            .expect("empty 429 should not clear now_playing")
            .track_name,
        "Airbag"
    );

    // Podcast episode is ignored (returns None), clearing the old Spotify music track.
    app.job(SyncSpotifyConnection {
        connection_id: connection.id,
    })
    .await
    .assert_succeeded();
    assert!(NowPlaying::active_for(user.id).await?.is_none());

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn spotify_sync_refreshes_and_retries_when_recently_played_returns_401(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let connection = create!(SpotifyConnection {
        user: &user,
        access_token: "revoked-early-token",
        refresh_token: "valid-refresh-token",
        expires_at: laravel::now().timestamp().plus(30.minutes()),
    })
    .await?;

    let http = client::fake()
        .with(
            "accounts.spotify.com/api/token",
            json!({
                "access_token": "retried-fresh-token",
                "expires_in": 3600
            }),
        )
        .with(
            "api.spotify.com/v1/me/player/recently-played*",
            client::sequence().push(401).push(json!({
                "items": [{
                    "played_at": "2026-12-01T19:00:00Z",
                    "track": {
                        "id": "track-retry",
                        "name": "Let Down",
                        "duration_ms": 299_000,
                        "artists": [{ "name": "Radiohead" }],
                        "album": { "name": "OK Computer", "images": [] }
                    }
                }]
            })),
        )
        .with("api.spotify.com/v1/me/player/currently-playing", 204);

    app.job(SyncSpotifyConnection {
        connection_id: connection.id,
    })
    .await
    .assert_succeeded();

    let updated = SpotifyConnection::find_or_fail(connection.id).await?;
    assert_eq!(updated.access_token.as_str(), "retried-fresh-token");
    assert!(!updated.needs_reauth);

    let listens = Listen::query().filter(Listen::user_id.eq(user.id)).get().await?;
    assert_eq!(listens.len(), 1);
    assert_eq!(listens[0].track_name, "Let Down");

    // 401 recently-played + token refresh + retry recently-played + currently-playing = 4 requests.
    http.assert_sent_count(4);

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn spotify_sync_mirrors_300px_artwork_and_falls_back_to_external_url_on_cdn_error(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let user = User::factory().create().await?;

    let connection = create!(SpotifyConnection {
        user: &user,
        access_token: "valid-token",
        refresh_token: "refresh-token",
        expires_at: laravel::now().timestamp().plus(30.minutes()),
    })
    .await?;

    let http = client::fake()
        .with(
            "api.spotify.com/v1/me/player/recently-played*",
            json!({
                "items": [
                    {
                        "played_at": "2026-12-01T20:00:00Z",
                        "track": {
                            "id": "track-ok",
                            "name": "Weird Fishes",
                            "duration_ms": 318_000,
                            "artists": [{ "name": "Radiohead" }],
                            "album": {
                                "name": "In Rainbows",
                                "images": [
                                    { "url": "https://i.scdn.co/image/ab67616d0000b27311111111", "width": 640, "height": 640 },
                                    { "url": "https://i.scdn.co/image/ab67616d00001e0211111111", "width": 300, "height": 300 },
                                    { "url": "https://i.scdn.co/image/ab67616d0000485111111111", "width": 64, "height": 64 }
                                ]
                            }
                        }
                    },
                    {
                        "played_at": "2026-12-01T20:05:00Z",
                        "track": {
                            "id": "track-cdn-err",
                            "name": "Jóga",
                            "duration_ms": 305_000,
                            "artists": [{ "name": "Björk" }],
                            "album": {
                                "name": "Homogenic",
                                "images": [
                                    { "url": "https://i.scdn.co/image/ab67616d00001e0222222222", "width": 300, "height": 300 }
                                ]
                            }
                        }
                    }
                ]
            }),
        )
        .with(
            "i.scdn.co/image/ab67616d00001e0211111111",
            client::response().body(JPEG),
        )
        .with("i.scdn.co/image/ab67616d00001e0222222222", 503)
        .with("api.spotify.com/v1/me/player/currently-playing", 204)
        .prevent_stray_requests();

    app.job(SyncSpotifyConnection {
        connection_id: connection.id,
    })
    .await
    .assert_succeeded();

    let key = Artwork::key_for("Radiohead", "In Rainbows");
    let path = format!("artwork/{}/{key}.jpg", &key[..2]);
    disk.assert_contents(&path, JPEG).await;
    let local_url = storage::disk("public")?.url(&path).await?;

    let listens = Listen::query()
        .filter(Listen::user_id.eq(user.id))
        .order_by(Listen::played_at.asc())
        .get()
        .await?;
    assert_eq!(listens.len(), 2);
    assert_eq!(listens[0].artwork_url.as_deref(), Some(local_url.as_str()));
    assert_eq!(
        listens[1].artwork_url.as_deref(),
        Some("https://i.scdn.co/image/ab67616d00001e0222222222")
    );

    // The 640px and 64px variants were never requested.
    http.assert_not_sent(|request| request.url().contains("b27311111111"));
    http.assert_not_sent(|request| request.url().contains("485111111111"));

    Ok(())
}
