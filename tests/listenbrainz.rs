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
async fn submit_listens_records_single_import_playing_now_and_deduplicates_across_sources(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (_token, plaintext) = ApiToken::generate_for(&user, "Web Scrobbler").await?;
    let base_secs = laravel::now().timestamp().as_second() - 3600;

    let single = json!({
        "listen_type": "single",
        "payload": [{
            "listened_at": base_secs,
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

    // Re-submitting the exact same scrobble should deduplicate cleanly.
    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(single)
        .await
        .assert_ok();

    // A second source reporting the same play 45s later (start vs stop time) should also deduplicate.
    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(json!({
            "listen_type": "single",
            "payload": [{
                "listened_at": base_secs + 45,
                "track_metadata": {
                    "artist_name": "radiohead",
                    "track_name": "weird fishes/arpeggi",
                    "additional_info": { "music_service_name": "Spotify" }
                }
            }]
        }))
        .await
        .assert_ok();

    assert_eq!(Listen::query().filter(Listen::user_id.eq(user.id)).count().await?, 1);

    let batch = json!({
        "listen_type": "import",
        "payload": [
            {
                "listened_at": base_secs + 600,
                "track_metadata": {
                    "artist_name": "Khruangbin",
                    "track_name": "Time (You and I)",
                    "release_name": "Mordechai"
                }
            },
            {
                "listened_at": base_secs + 600,
                "track_metadata": {
                    "artist_name": "Different Artist",
                    "track_name": "Time (You and I)"
                }
            }
        ]
    });

    app.post("/1/submit-listens")
        .header("authorization", format!("Bearer {plaintext}"))
        .json(batch)
        .await
        .assert_ok();

    // Same track title by a different artist at the same timestamp is preserved.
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

#[laravel::test]
async fn submit_listens_rejects_invalid_timestamps_empty_names_and_bad_batches(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (_token, plaintext) = ApiToken::generate_for(&user, "Validator").await?;
    let now_secs = laravel::now().timestamp().as_second();

    // Missing listened_at on single
    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(json!({
            "listen_type": "single",
            "payload": [{ "track_metadata": { "artist_name": "A", "track_name": "B" } }]
        }))
        .await
        .assert_bad_request();

    // Millisecond timestamp (13 digits)
    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(json!({
            "listen_type": "single",
            "payload": [{
                "listened_at": now_secs * 1000,
                "track_metadata": { "artist_name": "A", "track_name": "B" }
            }]
        }))
        .await
        .assert_bad_request();

    // Negative / pre-2000 timestamp
    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(json!({
            "listen_type": "single",
            "payload": [{
                "listened_at": -50,
                "track_metadata": { "artist_name": "A", "track_name": "B" }
            }]
        }))
        .await
        .assert_bad_request();

    // Far-future timestamp
    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(json!({
            "listen_type": "single",
            "payload": [{
                "listened_at": now_secs + 86_400,
                "track_metadata": { "artist_name": "A", "track_name": "B" }
            }]
        }))
        .await
        .assert_bad_request();

    // Empty/whitespace track or artist name
    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(json!({
            "listen_type": "single",
            "payload": [{
                "listened_at": now_secs - 60,
                "track_metadata": { "artist_name": "   ", "track_name": "Song" }
            }]
        }))
        .await
        .assert_bad_request();

    // single with >1 item
    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(json!({
            "listen_type": "single",
            "payload": [
                { "listened_at": now_secs - 120, "track_metadata": { "artist_name": "A", "track_name": "1" } },
                { "listened_at": now_secs - 60, "track_metadata": { "artist_name": "A", "track_name": "2" } }
            ]
        }))
        .await
        .assert_bad_request();

    // Unknown listen_type
    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(json!({
            "listen_type": "bogus",
            "payload": [{
                "listened_at": now_secs - 60,
                "track_metadata": { "artist_name": "A", "track_name": "B" }
            }]
        }))
        .await
        .assert_bad_request();

    // Malformed JSON
    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .header("content-type", "application/json")
        .body("{not valid json")
        .await
        .assert_bad_request();

    // Oversized batch (>1000 items)
    let oversized: Vec<_> = (0..1001)
        .map(|i| {
            json!({
                "listened_at": now_secs - 2000 + i,
                "track_metadata": { "artist_name": "A", "track_name": format!("Track {i}") }
            })
        })
        .collect();
    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(json!({ "listen_type": "import", "payload": oversized }))
        .await
        .assert_bad_request();

    // Huge duration values are clamped safely instead of overflowing SUM(duration_ms)
    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(json!({
            "listen_type": "single",
            "payload": [{
                "listened_at": now_secs - 300,
                "track_metadata": {
                    "artist_name": "Long",
                    "track_name": "Track",
                    "additional_info": { "duration_ms": i64::MAX }
                }
            }]
        }))
        .await
        .assert_ok();

    let stored = Listen::first_where(Listen::user_id.eq(user.id))
        .await?
        .expect("clamped listen should exist");
    assert_eq!(stored.duration_ms, Some(86_400_000));

    Ok(())
}

#[laravel::test]
async fn dedup_merges_cross_source_start_vs_end_and_unicode_while_preserving_same_source_repeats(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (_token, plaintext) = ApiToken::generate_for(&user, "Dedup Tester").await?;
    let base_secs = laravel::now().timestamp().as_second() - 7200;

    // 1. Cross-source start-vs-end for a 318s track (T on Apple Music, T+318 on Spotify) -> 1 row.
    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(json!({
            "listen_type": "single",
            "payload": [{
                "listened_at": base_secs,
                "track_metadata": {
                    "artist_name": "Radiohead",
                    "track_name": "Weird Fishes/Arpeggi",
                    "additional_info": {
                        "duration_ms": 318_000,
                        "music_service_name": "Apple Music"
                    }
                }
            }]
        }))
        .await
        .assert_ok();

    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(json!({
            "listen_type": "single",
            "payload": [{
                "listened_at": base_secs + 318,
                "track_metadata": {
                    "artist_name": "Radiohead",
                    "track_name": "Weird Fishes/Arpeggi",
                    "additional_info": {
                        "duration_ms": 318_000,
                        "music_service_name": "Spotify"
                    }
                }
            }]
        }))
        .await
        .assert_ok();

    assert_eq!(Listen::query().filter(Listen::user_id.eq(user.id)).count().await?, 1);

    // 2. Cross-source long track (>5 min: 420s track at T and T+425 across sources) -> 1 new row.
    let long_base = base_secs + 1200;
    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(json!({
            "listen_type": "single",
            "payload": [{
                "listened_at": long_base,
                "track_metadata": {
                    "artist_name": "Godspeed You! Black Emperor",
                    "track_name": "Storm",
                    "additional_info": {
                        "duration_ms": 420_000,
                        "music_service_name": "Apple Music"
                    }
                }
            }]
        }))
        .await
        .assert_ok();

    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(json!({
            "listen_type": "single",
            "payload": [{
                "listened_at": long_base + 425,
                "track_metadata": {
                    "artist_name": "Godspeed You! Black Emperor",
                    "track_name": "Storm",
                    "additional_info": {
                        "music_service_name": "Spotify"
                    }
                }
            }]
        }))
        .await
        .assert_ok();

    assert_eq!(Listen::query().filter(Listen::user_id.eq(user.id)).count().await?, 2);

    // 3. Same-source repeat play of a 200s track (T and T+200) must BOTH be preserved.
    let repeat_base = base_secs + 2400;
    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(json!({
            "listen_type": "import",
            "payload": [
                {
                    "listened_at": repeat_base,
                    "track_metadata": {
                        "artist_name": "Alvvays",
                        "track_name": "Archie, Marry Me",
                        "additional_info": { "duration_ms": 200_000, "music_service_name": "Spotify" }
                    }
                },
                {
                    "listened_at": repeat_base + 200,
                    "track_metadata": {
                        "artist_name": "Alvvays",
                        "track_name": "Archie, Marry Me",
                        "additional_info": { "duration_ms": 200_000, "music_service_name": "Spotify" }
                    }
                }
            ]
        }))
        .await
        .assert_ok();

    assert_eq!(Listen::query().filter(Listen::user_id.eq(user.id)).count().await?, 4);

    // 4. Short 45s track played twice 50s apart from the same source must BOTH be preserved.
    let short_base = base_secs + 3600;
    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(json!({
            "listen_type": "import",
            "payload": [
                {
                    "listened_at": short_base,
                    "track_metadata": {
                        "artist_name": "Guided by Voices",
                        "track_name": "A Salty Salute",
                        "additional_info": { "duration_ms": 45_000, "music_service_name": "Apple Music" }
                    }
                },
                {
                    "listened_at": short_base + 50,
                    "track_metadata": {
                        "artist_name": "Guided by Voices",
                        "track_name": "A Salty Salute",
                        "additional_info": { "duration_ms": 45_000, "music_service_name": "Apple Music" }
                    }
                }
            ]
        }))
        .await
        .assert_ok();

    assert_eq!(Listen::query().filter(Listen::user_id.eq(user.id)).count().await?, 6);

    // 5. Non-ASCII artist/track names deduplicate across sources even with different Unicode casing.
    let unicode_base = base_secs + 4800;
    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(json!({
            "listen_type": "single",
            "payload": [{
                "listened_at": unicode_base,
                "track_metadata": {
                    "artist_name": "Ólafur Arnalds",
                    "track_name": "Saman",
                    "additional_info": { "duration_ms": 135_000, "music_service_name": "Apple Music" }
                }
            }]
        }))
        .await
        .assert_ok();

    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(json!({
            "listen_type": "single",
            "payload": [{
                "listened_at": unicode_base + 30,
                "track_metadata": {
                    "artist_name": "ólafur arnalds",
                    "track_name": "SAMAN",
                    "additional_info": { "music_service_name": "Spotify" }
                }
            }]
        }))
        .await
        .assert_ok();

    assert_eq!(Listen::query().filter(Listen::user_id.eq(user.id)).count().await?, 7);

    Ok(())
}

#[laravel::test]
async fn submit_listens_truncates_overlong_names_and_rejects_mid_batch_invalid_items_atomically(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (_token, plaintext) = ApiToken::generate_for(&user, "Batch Tester").await?;
    let now_secs = laravel::now().timestamp().as_second();

    // Mid-batch validation error (item 0 valid, item 1 invalid) rejects entire batch with 0 inserts.
    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(json!({
            "listen_type": "import",
            "payload": [
                {
                    "listened_at": now_secs - 120,
                    "track_metadata": { "artist_name": "Valid Artist", "track_name": "Valid Track" }
                },
                {
                    "listened_at": -1,
                    "track_metadata": { "artist_name": "Bad Timestamp", "track_name": "Track" }
                }
            ]
        }))
        .await
        .assert_bad_request();

    assert_eq!(Listen::query().filter(Listen::user_id.eq(user.id)).count().await?, 0);

    // Over-long (>255 char) classical titles/artists are accepted and truncated to 255 chars.
    let long_artist = "A".repeat(300);
    let long_track = "Symphony ".repeat(40);
    app.post("/1/submit-listens")
        .header("authorization", format!("Token {plaintext}"))
        .json(json!({
            "listen_type": "single",
            "payload": [{
                "listened_at": now_secs - 60,
                "track_metadata": {
                    "artist_name": long_artist,
                    "track_name": long_track
                }
            }]
        }))
        .await
        .assert_ok();

    let stored = Listen::first_where(Listen::user_id.eq(user.id))
        .await?
        .expect("truncated listen should exist");
    assert_eq!(stored.artist_name.chars().count(), 255);
    assert_eq!(stored.track_name.chars().count(), 255);

    Ok(())
}

#[laravel::test]
async fn validate_token_enforces_rate_limit(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (_token, plaintext) = ApiToken::generate_for(&user, "Throttle Tester").await?;

    for _ in 0..60 {
        app.get("/1/validate-token")
            .header("authorization", format!("Token {plaintext}"))
            .await
            .assert_ok();
    }

    app.get("/1/validate-token")
        .header("authorization", format!("Token {plaintext}"))
        .await
        .assert_status(429);

    Ok(())
}
