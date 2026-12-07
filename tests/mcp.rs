use app::models::{ApiToken, Listen, NowPlaying, NowPlayingTrack, SpotifyConnection, User};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;

fn app_with_spotify() -> Application {
    app::testing::configure()
        .with_envs([
            ("SPOTIFY_CLIENT_ID", "test-client-id"),
            ("SPOTIFY_CLIENT_SECRET", "test-client-secret"),
        ])
        .create()
}

fn ts(iso: &str) -> Timestamp {
    iso.parse().expect("valid timestamp")
}

async fn create_token(user: &User) -> laravel::Result<String> {
    let (_, plaintext) = ApiToken::generate_for(user, "Claude MCP").await?;
    Ok(plaintext)
}

async fn call_tool(app: &Application, token: &str, name: &str, arguments: Value) -> Value {
    let response = app
        .post("/mcp")
        .token(token)
        .json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {
                "name": name,
                "arguments": arguments
            }
        }))
        .await;

    response.assert_ok();
    response.json()
}

fn parse_tool_json(rpc_response: &Value) -> Value {
    assert_eq!(
        rpc_response["result"]["isError"], false,
        "unexpected tool error: {rpc_response}"
    );
    let text = rpc_response["result"]["content"][0]["text"]
        .as_str()
        .expect("text content");
    serde_json::from_str(text).expect("tool text should be JSON")
}

#[laravel::test]
async fn mcp_requires_api_token_and_handles_protocol_lifecycle(app: Application) -> laravel::Result<()> {
    app.post("/mcp")
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }))
        .await
        .assert_unauthorized();

    let user = User::factory().create().await?;
    let token = create_token(&user).await?;

    // GET /mcp returns 405 Method Not Allowed for stateless Streamable HTTP.
    let get_resp = app.get("/mcp").token(&token).await;
    get_resp.assert_status(405);

    // Initialize negotiates protocol version and exposes tools + prompts.
    let init = app
        .post("/mcp")
        .token(&token)
        .json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-03-26",
                "capabilities": {},
                "clientInfo": { "name": "claude-code", "version": "1.0.0" }
            }
        }))
        .await;
    init.assert_ok();
    let init_json = init.json();
    assert_eq!(init_json["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(init_json["result"]["serverInfo"]["name"], "rewind");
    assert!(
        init_json["result"]["instructions"]
            .as_str()
            .unwrap_or("")
            .contains("Rewind")
    );

    // Notifications (no id) return 202 Accepted.
    app.post("/mcp")
        .token(&token)
        .json(json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        }))
        .await
        .assert_status(202);

    // Ping succeeds.
    let ping = app
        .post("/mcp")
        .token(&token)
        .json(json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" }))
        .await;
    ping.assert_ok();
    assert_eq!(ping.json()["result"], json!({}));

    // tools/list returns all 11 tools.
    let tools = app
        .post("/mcp")
        .token(&token)
        .json(json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list" }))
        .await;
    tools.assert_ok();
    let tool_list = tools.json()["result"]["tools"].as_array().cloned().unwrap_or_default();
    assert_eq!(tool_list.len(), 11);
    assert!(tool_list.iter().any(|t| t["name"] == "get_listening_stats"));
    assert!(tool_list.iter().any(|t| t["name"] == "create_spotify_playlist"));

    // prompts/list & prompts/get work.
    let prompts = app
        .post("/mcp")
        .token(&token)
        .json(json!({ "jsonrpc": "2.0", "id": 4, "method": "prompts/list" }))
        .await;
    prompts.assert_ok();
    assert!(
        prompts.json()["result"]["prompts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "seasonal_playlist")
    );

    let prompt = app
        .post("/mcp")
        .token(&token)
        .json(json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "prompts/get",
            "params": { "name": "seasonal_playlist", "arguments": { "month": "December" } }
        }))
        .await;
    prompt.assert_ok();
    assert!(
        prompt.json()["result"]["messages"][0]["content"]["text"]
            .as_str()
            .unwrap()
            .contains("December")
    );

    // Unknown method returns JSON-RPC -32601.
    let unknown = app
        .post("/mcp")
        .token(&token)
        .json(json!({ "jsonrpc": "2.0", "id": 6, "method": "does/not/exist" }))
        .await;
    unknown.assert_ok();
    assert_eq!(unknown.json()["error"]["code"], -32601);

    Ok(())
}

#[laravel::test]
async fn mcp_december_across_years_stats_and_user_isolation(app: Application) -> laravel::Result<()> {
    let alice = User::factory().create().await?;
    let bob = User::factory().create().await?;
    let alice_token = create_token(&alice).await?;

    // Alice's December listens across 3 years + one July listen that should be excluded.
    let alice_listens = [
        (
            "Vince Guaraldi Trio",
            "Christmas Time Is Here",
            "A Charlie Brown Christmas",
            "spotify",
            Some("1234567890123456789012"),
            "2023-12-10T18:00:00Z",
        ),
        (
            "Vince Guaraldi Trio",
            "Christmas Time Is Here",
            "A Charlie Brown Christmas",
            "spotify",
            Some("1234567890123456789012"),
            "2023-12-12T18:00:00Z",
        ),
        (
            "Bon Iver",
            "Holocene",
            "Bon Iver",
            "lastfm",
            None,
            "2024-12-05T20:00:00Z",
        ),
        (
            "Fleet Foxes",
            "White Winter Hymnal",
            "Fleet Foxes",
            "spotify",
            Some("ABCDEFGHIJKLMNOPQRSTUV"),
            "2025-12-20T14:00:00Z",
        ),
        (
            "Daft Punk",
            "One More Time",
            "Discovery",
            "spotify",
            Some("9999999999999999999999"),
            "2024-07-15T12:00:00Z",
        ),
    ];

    for (artist, track, album, source, ext_id, played_at) in alice_listens {
        create!(Listen {
            user: &alice,
            artist_name: artist,
            track_name: track,
            release_name: Some(album),
            duration_ms: Some(200_000),
            external_id: ext_id.map(ToOwned::to_owned),
            source,
            played_at: ts(played_at),
        })
        .await?;
    }

    // Bob's December listen must never leak into Alice's MCP results.
    create!(Listen {
        user: &bob,
        artist_name: "Secret Bob Artist",
        track_name: "Bob Track",
        release_name: Some("Bob Album"),
        duration_ms: Some(180_000),
        source: "spotify",
        played_at: ts("2024-12-25T10:00:00Z"),
    })
    .await?;

    // Query December across all years grouped by year.
    let rpc = call_tool(
        &app,
        &alice_token,
        "get_listening_stats",
        json!({
            "month": 12,
            "group_by_year": true,
            "limit": 10
        }),
    )
    .await;

    let stats = parse_tool_json(&rpc);
    assert_eq!(stats["period_description"], "December across all years");
    assert_eq!(stats["total_listens"], 4);
    assert_eq!(stats["unique_artists"], 3);

    let by_year = stats["by_year"].as_array().expect("by_year array");
    assert_eq!(by_year.len(), 3);
    assert_eq!(by_year[0]["year"], "2023");
    assert_eq!(by_year[0]["total_listens"], 2);
    assert_eq!(by_year[0]["top_tracks"][0]["track_name"], "Christmas Time Is Here");
    assert_eq!(
        by_year[0]["top_tracks"][0]["spotify_track_id"],
        "1234567890123456789012"
    );

    assert_eq!(by_year[1]["year"], "2024");
    assert_eq!(by_year[1]["top_artists"][0]["artist_name"], "Bon Iver");

    assert_eq!(by_year[2]["year"], "2025");
    assert_eq!(by_year[2]["top_artists"][0]["artist_name"], "Fleet Foxes");
    assert_eq!(
        by_year[2]["top_tracks"][0]["spotify_track_id"],
        "ABCDEFGHIJKLMNOPQRSTUV"
    );

    // Verify search_listens also supports month across all years and isolates users.
    let search_rpc = call_tool(
        &app,
        &alice_token,
        "search_listens",
        json!({ "month": 12, "limit": 10 }),
    )
    .await;
    let search = parse_tool_json(&search_rpc);
    assert_eq!(search["total"], 4);
    let listens = search["listens"].as_array().unwrap();
    assert!(listens.iter().all(|l| l["artist_name"] != "Secret Bob Artist"));

    // Verify overview + now playing + artist/album/track reports.
    NowPlaying::set_for(
        alice.id,
        NowPlayingTrack {
            artist_name: "Radiohead".to_owned(),
            track_name: "Reckoner".to_owned(),
            release_name: Some("In Rainbows".to_owned()),
            duration_ms: Some(290_000),
            source: "spotify".to_owned(),
            artwork_url: None,
        },
    )
    .await?;

    let overview = parse_tool_json(&call_tool(&app, &alice_token, "get_listening_overview", json!({})).await);
    assert_eq!(overview["total_listens"], 5);
    assert_eq!(overview["now_playing"]["track_name"], "Reckoner");
    assert_eq!(overview["years"].as_array().unwrap().len(), 3);

    let artist =
        parse_tool_json(&call_tool(&app, &alice_token, "get_artist_report", json!({ "artist": "bon iver" })).await);
    assert_eq!(artist["artist_name"], "Bon Iver");
    assert_eq!(artist["summary"]["plays"], 1);

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn mcp_creates_spotify_playlist_resolving_history_ids_and_searching_fallback(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = create_token(&user).await?;

    // Expired token forces automatic refresh before creating the playlist.
    let connection = create!(SpotifyConnection {
        user: &user,
        spotify_user_id: Some("spotify-aaron"),
        display_name: Some("Aaron"),
        access_token: "expired-access",
        refresh_token: "valid-refresh",
        expires_at: laravel::now().timestamp().minus(5.minutes()),
        scopes: Some("user-read-recently-played playlist-modify-private playlist-modify-public"),
    })
    .await?;

    // Track 1 exists in Rewind with a Spotify external_id -> should NOT trigger Spotify search!
    create!(Listen {
        user: &user,
        artist_name: "Vince Guaraldi Trio",
        track_name: "Christmas Time Is Here",
        release_name: Some("A Charlie Brown Christmas"),
        external_id: Some("1234567890123456789012"),
        source: "spotify",
        played_at: ts("2023-12-10T18:00:00Z"),
    })
    .await?;

    // Track 2 was imported from Last.fm (no Spotify ID) -> should fall back to Spotify search.
    create!(Listen {
        user: &user,
        artist_name: "Bon Iver",
        track_name: "Holocene",
        release_name: Some("Bon Iver"),
        source: "lastfm",
        played_at: ts("2024-12-05T20:00:00Z"),
    })
    .await?;

    let http = client::fake()
        .with(
            "accounts.spotify.com/api/token",
            json!({
                "access_token": "fresh-access-token",
                "refresh_token": "valid-refresh",
                "expires_in": 3600,
                "scope": "user-read-recently-played playlist-modify-private playlist-modify-public"
            }),
        )
        .with(
            "api.spotify.com/v1/search*",
            json!({
                "tracks": {
                    "items": [
                        {
                            "id": "BBBBBBBBBBBBBBBBBBBBBB",
                            "name": "Holocene",
                            "duration_ms": 336_000,
                            "artists": [{ "name": "Bon Iver" }],
                            "album": { "name": "Bon Iver", "images": [] }
                        }
                    ]
                }
            }),
        )
        .with(
            "api.spotify.com/v1/users/spotify-aaron/playlists",
            json!({
                "id": "playlist-dec-1",
                "name": "Decembers Through the Years",
                "description": "Winter listening from 2023-2025",
                "public": false,
                "uri": "spotify:playlist:playlist-dec-1",
                "external_urls": {
                    "spotify": "https://open.spotify.com/playlist/playlist-dec-1"
                }
            }),
        )
        .with(
            "api.spotify.com/v1/playlists/playlist-dec-1/tracks",
            json!({ "snapshot_id": "snap-1" }),
        );

    let rpc = call_tool(
        &app,
        &token,
        "create_spotify_playlist",
        json!({
            "name": "Decembers Through the Years",
            "description": "Winter listening from 2023-2025",
            "public": false,
            "tracks": [
                { "artist": "Vince Guaraldi Trio", "track": "Christmas Time Is Here" },
                { "artist": "Vince Guaraldi Trio", "track": "Christmas Time Is Here" },
                { "artist": "Bon Iver", "track": "Holocene" },
                { "spotify_id": "CCCCCCCCCCCCCCCCCCCCCC", "artist": "Fleet Foxes", "track": "White Winter Hymnal" }
            ]
        }),
    )
    .await;

    let result = parse_tool_json(&rpc);
    assert_eq!(result["playlist_id"], "playlist-dec-1");
    assert_eq!(result["url"], "https://open.spotify.com/playlist/playlist-dec-1");
    assert_eq!(result["requested_count"], 4);
    assert_eq!(result["added_count"], 3); // duplicate Vince Guaraldi removed
    assert_eq!(result["unmatched_tracks"].as_array().unwrap().len(), 0);

    let added = result["added_tracks"].as_array().unwrap();
    assert_eq!(added[0]["matched_via"], "rewind_history");
    assert_eq!(added[0]["spotify_uri"], "spotify:track:1234567890123456789012");
    assert_eq!(added[1]["matched_via"], "spotify_search");
    assert_eq!(added[1]["spotify_uri"], "spotify:track:BBBBBBBBBBBBBBBBBBBBBB");
    assert_eq!(added[2]["matched_via"], "direct_uri");
    assert_eq!(added[2]["spotify_uri"], "spotify:track:CCCCCCCCCCCCCCCCCCCCCC");

    // 1 token refresh + 1 search (only Bon Iver!) + 1 create playlist + 1 add tracks = 4 requests.
    http.assert_sent_count(4);

    let updated = SpotifyConnection::find_or_fail(connection.id).await?;
    assert_eq!(updated.access_token.as_str(), "fresh-access-token");

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn mcp_chunks_large_playlists_into_batches_of_100(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = create_token(&user).await?;

    create!(SpotifyConnection {
        user: &user,
        spotify_user_id: Some("spotify-u2"),
        display_name: Some("Aaron"),
        access_token: "valid-token",
        refresh_token: "valid-refresh",
        expires_at: laravel::now().timestamp().plus(30.minutes()),
        scopes: Some("playlist-modify-private playlist-modify-public"),
    })
    .await?;

    let http = client::fake()
        .with(
            "api.spotify.com/v1/users/spotify-u2/playlists",
            json!({
                "id": "playlist-big",
                "name": "Big Playlist",
                "public": false,
                "uri": "spotify:playlist:playlist-big",
                "external_urls": { "spotify": "https://open.spotify.com/playlist/playlist-big" }
            }),
        )
        .with(
            "api.spotify.com/v1/playlists/playlist-big/tracks",
            json!({ "snapshot_id": "snap-chunk" }),
        );

    let tracks: Vec<Value> = (0..120).map(|i| json!({ "spotify_id": format!("{i:0>22}") })).collect();

    let rpc = call_tool(
        &app,
        &token,
        "create_spotify_playlist",
        json!({
            "name": "Big Playlist",
            "tracks": tracks
        }),
    )
    .await;

    let result = parse_tool_json(&rpc);
    assert_eq!(result["added_count"], 120);

    // 1 create playlist + 2 add-tracks chunks (100 + 20) = 3 requests.
    http.assert_sent_count(3);

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn mcp_reports_clear_error_when_spotify_missing_or_lacking_playlist_scopes(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = create_token(&user).await?;

    // No Spotify connection yet.
    let no_conn = call_tool(
        &app,
        &token,
        "create_spotify_playlist",
        json!({ "name": "Test Playlist", "tracks": [] }),
    )
    .await;
    assert_eq!(no_conn["result"]["isError"], true);
    assert!(
        no_conn["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("No Spotify account is connected")
    );

    // Connected, but Spotify returns 403 because old token lacks playlist scopes.
    create!(SpotifyConnection {
        user: &user,
        spotify_user_id: Some("spotify-old"),
        display_name: Some("Aaron"),
        access_token: "old-scope-token",
        refresh_token: "old-refresh",
        expires_at: laravel::now().timestamp().plus(30.minutes()),
    })
    .await?;

    let _http = client::fake().with(
        "api.spotify.com/v1/users/spotify-old/playlists",
        client::response().status(403).json(json!({
            "error": { "status": 403, "message": "Insufficient client scope" }
        })),
    );

    let forbidden = call_tool(
        &app,
        &token,
        "create_spotify_playlist",
        json!({ "name": "Test Playlist", "tracks": [] }),
    )
    .await;
    assert_eq!(forbidden["result"]["isError"], true);
    assert!(
        forbidden["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("missing playlist permissions")
    );

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn mcp_lists_and_appends_to_spotify_playlists(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = create_token(&user).await?;

    create!(SpotifyConnection {
        user: &user,
        spotify_user_id: Some("spotify-u3"),
        display_name: Some("Aaron"),
        access_token: "valid-token",
        refresh_token: "valid-refresh",
        expires_at: laravel::now().timestamp().plus(30.minutes()),
        scopes: Some("playlist-modify-private playlist-read-private"),
    })
    .await?;

    let http = client::fake()
        .with(
            "api.spotify.com/v1/me/playlists*",
            json!({
                "items": [{
                    "id": "pl-existing",
                    "name": "Winter Mix",
                    "description": "Cozy",
                    "public": false,
                    "uri": "spotify:playlist:pl-existing",
                    "external_urls": { "spotify": "https://open.spotify.com/playlist/pl-existing" },
                    "tracks": { "total": 12 }
                }]
            }),
        )
        .with(
            "api.spotify.com/v1/playlists/pl-existing/tracks",
            json!({ "snapshot_id": "snap-2" }),
        );

    let list = parse_tool_json(&call_tool(&app, &token, "list_spotify_playlists", json!({})).await);
    assert_eq!(list["playlists"][0]["id"], "pl-existing");
    assert_eq!(list["playlists"][0]["track_count"], 12);

    let added = parse_tool_json(
        &call_tool(
            &app,
            &token,
            "add_tracks_to_spotify_playlist",
            json!({
                "playlist_id": "pl-existing",
                "tracks": [{ "spotify_uri": "spotify:track:1234567890123456789012" }]
            }),
        )
        .await,
    );
    assert_eq!(added["added_count"], 1);
    http.assert_sent_count(2);

    Ok(())
}
