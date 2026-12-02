use app::console::import_lastfm::{import_lastfm_entries, parse_lastfm_export, parse_lastfm_timestamp};
use app::models::{Listen, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

#[laravel::test]
async fn import_lastfm_handles_headerless_csv_unicode_quotes_and_is_idempotent(
    _app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    // Headerless 4-column export format (`artist,album,track,date`) from benjaminbenben.com/lastfm-to-csv
    let csv = concat!(
        "\u{feff}",
        "Radiohead,\"In Rainbows\",\"Weird Fishes/Arpeggi\",\"01 Dec 2026 18:00\"\r\n",
        "\"Ólafur Arnalds\",\"re:member\",\"Saman\",\"01 Dec 2026, 18:05\"\r\n",
        "\"Tyler, The Creator\",\"IGOR\",\"EARFQUAKE\",\"14 Feb 2019 22:34\"\r\n",
        "\"Artist\",\"Album\",\"Track with \"\"quotes\"\"\",\"2025-07-04 12:30:45\"\r\n",
        "\"Missing Date\",\"Album\",\"Track\",\"\"\r\n",
        "\"\",\"Album\",\"No Artist\",\"01 Dec 2026 18:10\"\r\n",
    );

    let (entries, skipped) = parse_lastfm_export(csv).expect("CSV should parse");
    assert_eq!(entries.len(), 4);
    assert_eq!(skipped, 2);

    let first = import_lastfm_entries(user.id, entries.clone(), false).await?;
    assert_eq!(first.recorded, 4);
    assert_eq!(first.duplicates, 0);

    let stored = Listen::query()
        .filter(Listen::user_id.eq(user.id))
        .order_by(Listen::played_at.desc())
        .get()
        .await?;
    assert_eq!(stored.len(), 4);
    assert_eq!(stored[0].artist_name, "Ólafur Arnalds");
    assert_eq!(stored[0].source, "lastfm_import");
    assert!(stored[0].raw_payload.is_none());
    assert!(stored.iter().any(|l| l.artist_name == "Tyler, The Creator"));
    assert!(stored.iter().any(|l| l.track_name == "Track with \"quotes\""));

    // Re-importing the exact same export is 100% idempotent.
    let second = import_lastfm_entries(user.id, entries, false).await?;
    assert_eq!(second.recorded, 0);
    assert_eq!(second.duplicates, 4);
    assert_eq!(Listen::query().filter(Listen::user_id.eq(user.id)).count().await?, 4);

    Ok(())
}

#[laravel::test]
async fn import_lastfm_handles_headered_csv_and_lastfm_api_json(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    // Headered multi-column CSV (e.g., lastfm-export tools with uts + mbids).
    let headered_csv = concat!(
        "uts,utc_time,artist,artist_mbid,album,album_mbid,track,track_mbid\n",
        "1733076000,01 Dec 2024 18:00,Boards of Canada,mb-a1,Music Has the Right to Children,mb-al1,Roygbiv,mb-track-1\n",
        "1733076300,01 Dec 2024 18:05,Four Tet,,Three,,Loved,\n",
    );

    let (csv_entries, csv_skipped) = parse_lastfm_export(headered_csv).expect("headered CSV should parse");
    assert_eq!(csv_entries.len(), 2);
    assert_eq!(csv_skipped, 0);
    assert_eq!(csv_entries[0].external_id.as_deref(), Some("mb-track-1"));

    // Last.fm API `recenttracks.track` JSON export (including a nowplaying entry that must be skipped).
    let json = r##"{
        "recenttracks": {
            "track": [
                {
                    "artist": { "#text": "Currently Playing" },
                    "name": "Live Track",
                    "@attr": { "nowplaying": "true" }
                },
                {
                    "artist": { "#text": "Khruangbin" },
                    "album": { "#text": "Mordechai" },
                    "name": "Time (You and I)",
                    "mbid": "mb-khru-1",
                    "date": { "uts": "1733076900", "#text": "01 Dec 2024, 18:15" }
                }
            ]
        }
    }"##;

    let (json_entries, json_skipped) = parse_lastfm_export(json).expect("JSON should parse");
    assert_eq!(json_entries.len(), 1);
    assert_eq!(json_skipped, 1);

    let all_entries = [csv_entries, json_entries].concat();
    let outcome = import_lastfm_entries(user.id, all_entries, false).await?;
    assert_eq!(outcome.recorded, 3);
    assert_eq!(outcome.duplicates, 0);

    assert_eq!(Listen::query().filter(Listen::user_id.eq(user.id)).count().await?, 3);

    Ok(())
}

#[laravel::test]
async fn import_lastfm_bulk_handles_multi_batch_inserts_and_optional_cross_source_dedup(
    _app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let base_secs = 1_733_000_000i64;

    // Seed an existing Spotify scrobble at base_secs.
    create!(Listen {
        user: &user,
        artist_name: "Radiohead",
        track_name: "Reckoner",
        release_name: Some("In Rainbows"),
        duration_ms: Some(290_000),
        source: "spotify",
        played_at: Timestamp::from_second(base_secs).expect("valid ts"),
    })
    .await?;

    // With cross_source_dedup = true, a Last.fm play 30s later for the same track deduplicates.
    let (overlap_entries, _) = parse_lastfm_export(&format!(
        "artist,album,track,uts\nRadiohead,In Rainbows,Reckoner,{}\n",
        base_secs + 30
    ))
    .expect("overlap CSV should parse");
    let overlap_outcome = import_lastfm_entries(user.id, overlap_entries, true).await?;
    assert_eq!(overlap_outcome.recorded, 0);
    assert_eq!(overlap_outcome.duplicates, 1);

    // Bulk multi-batch insert (> 500 rows to exercise chunking across SQLite multi-row statements).
    let mut lines = String::from("artist,album,track,uts\n");
    for i in 0..650i64 {
        lines.push_str(&format!(
            "Bulk Artist,Bulk Album,Track {i},{}\n",
            base_secs - 10_000 - i * 200
        ));
    }
    let (bulk_entries, bulk_skipped) = parse_lastfm_export(&lines).expect("bulk CSV should parse");
    assert_eq!(bulk_entries.len(), 650);
    assert_eq!(bulk_skipped, 0);

    let bulk_outcome = import_lastfm_entries(user.id, bulk_entries, false).await?;
    assert_eq!(bulk_outcome.recorded, 650);
    assert_eq!(bulk_outcome.duplicates, 0);
    assert_eq!(Listen::query().filter(Listen::user_id.eq(user.id)).count().await?, 651);

    // Spot-check timestamp parser formats (seconds, milliseconds, RFC3339, invalid).
    assert!(parse_lastfm_timestamp("1733076000").is_some());
    assert!(parse_lastfm_timestamp("1733076000000").is_some());
    assert!(parse_lastfm_timestamp("2026-12-01T18:00:00Z").is_some());
    assert!(parse_lastfm_timestamp("not-a-date").is_none());

    Ok(())
}

#[laravel::test]
async fn import_lastfm_supports_lastfmstats_json_and_semicolon_csv(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    // Exact lastfmstats.com JSON format (`lastfmstats-<user>.json`)
    let json = r#"{
        "username": "aarich21",
        "scrobbles": [
            {
                "track": "Weird Fishes/Arpeggi",
                "artist": "Radiohead",
                "album": "In Rainbows",
                "albumId": "abc",
                "date": 1733076000000
            }
        ]
    }"#;

    let (json_entries, json_skipped) = parse_lastfm_export(json).expect("lastfmstats JSON should parse");
    assert_eq!(json_entries.len(), 1);
    assert_eq!(json_skipped, 0);
    assert_eq!(json_entries[0].artist_name, "Radiohead");
    assert_eq!(json_entries[0].track_name, "Weird Fishes/Arpeggi");
    assert_eq!(json_entries[0].release_name.as_deref(), Some("In Rainbows"));
    assert_eq!(json_entries[0].played_at.as_second(), 1_733_076_000);

    // Exact lastfmstats.com CSV format (`;` delimiter + `Date#<username>` header + ms timestamps)
    let csv = concat!(
        "\u{feff}",
        "Artist;Album;AlbumId;Track;Date#aarich21\r\n",
        "\"Tyler, The Creator\";\"IGOR\";\"\";\"EARFQUAKE\";1733076300000\r\n",
    );

    let (csv_entries, csv_skipped) = parse_lastfm_export(csv).expect("lastfmstats CSV should parse");
    assert_eq!(csv_entries.len(), 1);
    assert_eq!(csv_skipped, 0);
    assert_eq!(csv_entries[0].artist_name, "Tyler, The Creator");
    assert_eq!(csv_entries[0].track_name, "EARFQUAKE");
    assert_eq!(csv_entries[0].played_at.as_second(), 1_733_076_300);

    let outcome = import_lastfm_entries(user.id, [json_entries, csv_entries].concat(), false).await?;
    assert_eq!(outcome.recorded, 2);
    assert_eq!(outcome.duplicates, 0);

    Ok(())
}
