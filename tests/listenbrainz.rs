use app::models::{ApiToken, Listen, NowPlaying, User};
use laravel::testing::prelude::*;

#[laravel::test]
async fn validate_token_supports_listenbrainz_header_and_query_param(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (_token, plaintext) = ApiToken::generate_for(&user, "Pano Scrobbler").await?;

    app.get("/1/validate-token")
        .header("authorization", format!("Token {plaintext}"))
        .await
        .assert_ok()
        .assert_json(json!({
            "code": 200,
            "message": "Token valid.",
            "valid": true,
            "user_name": user.username,
        }));

    app.get(format!("/1/validate-token?token={plaintext}"))
        .await
        .assert_ok()
        .assert_json_path("valid", true)
        .assert_json_path("user_name", &user.username);

    app.get("/1/validate-token")
        .header("authorization", "Token rw_does_not_exist")
        .await
        .assert_ok()
        .assert_json_path("valid", false);

    Ok(())
}

#[laravel::test]
async fn submit_listens_rejects_unauthenticated_requests_with_401_json(app: Application) {
    app.post("/1/submit-listens")
        .header("content-type", "application/json")
        .body(r#"{"listen_type":"single","payload":[]}"#)
        .await
        .assert_unauthorized();
}

#[laravel::test]
async fn submit_listens_records_single_import_playing_now_and_deduplicates(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (_token, plaintext) = ApiToken::generate_for(&user, "Web Scrobbler").await?;

    let single = json!({
        "listen_type": "single",
        "payload": [{
            "listened_at": 1_764_600_000,
            "track_metadata": {
                "artist_name": "Radiohead",
                "track_name": "Weird Fishes/Arpeggi",
                "release_name": "In Rainbows",
                "additional_info": {
                    "duration_ms": 318_000,
                    "isrc": "GBSTK0700004",
                    "music_service_name": "Apple Music"
                }
            }
        }]
    });

    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(single.clone())
        .await
        .assert_ok()
        .assert_json(json!({ "status": "ok" }));

    // Re-submitting the same scrobble should deduplicate cleanly.
    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(single)
        .await
        .assert_ok();

    let count = Listen::query().filter(Listen::user_id.eq(user.id)).count().await?;
    assert_eq!(count, 1);

    let batch = json!({
        "listen_type": "import",
        "payload": [
            {
                "listened_at": 1_764_600_400,
                "track_metadata": {
                    "artist_name": "Khruangbin",
                    "track_name": "Time (You and I)",
                    "release_name": "Mordechai"
                }
            },
            {
                "listened_at": 1_764_600_800,
                "track_metadata": {
                    "artist_name": "Floating Points",
                    "track_name": "Vocoder"
                }
            }
        ]
    });

    app.post("/1/submit-listens")
        .header("authorization", format!("Bearer {plaintext}"))
        .json(batch)
        .await
        .assert_ok();

    assert_eq!(Listen::query().filter(Listen::user_id.eq(user.id)).count().await?, 3);

    let playing = json!({
        "listen_type": "playing_now",
        "payload": [{
            "track_metadata": {
                "artist_name": "Four Tet",
                "track_name": "Loved",
                "release_name": "Three",
                "additional_info": {
                    "duration": 243,
                    "media_player": "Web Scrobbler"
                }
            }
        }]
    });

    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(playing)
        .await
        .assert_ok();

    let active = NowPlaying::active_for(user.id)
        .await?
        .expect("now playing should be active");
    assert_eq!(active.artist_name, "Four Tet");
    assert_eq!(active.track_name, "Loved");
    assert_eq!(active.duration_ms, Some(243_000));
    assert_eq!(active.source, "Web Scrobbler");

    Ok(())
}
