use app::jobs::SyncSpotifyConnection;
use app::models::{Listen, NowPlaying, SpotifyConnection, User};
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

#[laravel::test(app = app_with_spotify)]
async fn spotify_sync_job_refreshes_expired_token_and_records_tracks(app: Application) -> laravel::Result<()> {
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
                "expires_in": 3600,
                "token_type": "Bearer"
            }),
        )
        .with(
            "api.spotify.com/v1/me/player/recently-played*",
            json!({
                "cursors": { "after": "1796148000000" },
                "items": [
                    {
                        "played_at": "2026-12-01T18:00:00Z",
                        "track": {
                            "id": "track-1",
                            "name": "Everything In Its Right Place",
                            "duration_ms": 251_000,
                            "artists": [{ "name": "Radiohead" }],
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
        .with(
            "api.spotify.com/v1/me/player/currently-playing",
            json!({
                "is_playing": true,
                "currently_playing_type": "track",
                "item": {
                    "id": "track-2",
                    "name": "Idioteque",
                    "duration_ms": 309_000,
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

    http.assert_sent_count(3);

    let updated = SpotifyConnection::find_or_fail(connection.id).await?;
    assert_eq!(updated.access_token.as_str(), "fresh-access-token");
    assert_eq!(updated.last_cursor_ms, Some(1_796_148_000_000));
    assert!(updated.last_synced_at.is_some());
    assert!(updated.last_error.is_none());

    let listens = Listen::query().filter(Listen::user_id.eq(user.id)).get().await?;
    assert_eq!(listens.len(), 1);
    assert_eq!(listens[0].artist_name, "Radiohead");
    assert_eq!(listens[0].track_name, "Everything In Its Right Place");
    assert_eq!(listens[0].isrc.as_deref(), Some("GBAYE0000602"));
    assert_eq!(listens[0].artwork_url.as_deref(), Some("https://img.example/kida.jpg"));

    let active = NowPlaying::active_for(user.id)
        .await?
        .expect("currently playing track should be saved");
    assert_eq!(active.track_name, "Idioteque");

    Ok(())
}
