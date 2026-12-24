//! An Apple Music library uploaded by the iPhone app, matched on Spotify and added to it.

use app::jobs::TransferToSpotify;
use app::models::{ApiToken, LibrarySnapshot, SnapshotItem, SnapshotPlaylist, SpotifyConnection, User};
use laravel::http::Method;
use laravel::http::client::{self, Request};
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;
use serde_json::Value;

const SCOPES: &str =
    "user-library-modify user-follow-modify playlist-modify-private playlist-modify-public user-library-read";

fn app_with_spotify() -> Application {
    app::testing::configure()
        .with_envs([
            ("SPOTIFY_CLIENT_ID", "test-client-id"),
            ("SPOTIFY_CLIENT_SECRET", "test-client-secret"),
        ])
        .create()
}

async fn connect(user: &User, scopes: &str) -> laravel::Result<SpotifyConnection> {
    create!(SpotifyConnection {
        user: user,
        spotify_user_id: Some("me"),
        access_token: "access",
        refresh_token: "refresh",
        expires_at: laravel::now().timestamp().plus(1.hour()),
        scopes: Some(scopes.to_owned()),
    })
    .await
}

fn song(position: i64, name: &str, isrc: Option<&str>, kind: &str) -> Value {
    json!({ "kind": kind, "position": position, "external_id": format!("i.{name}"), "name": name,
            "artist_name": "Artist", "album_name": "Album", "isrc": isrc })
}

fn saved_songs() -> Value {
    json!([
        song(0, "One", Some("ISRCONE"), "saved_track"),
        song(1, "Two", None, "saved_track"),
        song(2, "Missing", Some("ISRCNONE"), "saved_track"),
    ])
}

fn playlist() -> Value {
    json!({ "external_id": "p.road", "name": "Road trip", "description": "Songs for\nthe car" })
}

/// Sends a library the way the phone does, and returns the finished upload's ID.
async fn upload(app: &Application, token: &str, playlist_songs: Value) -> i64 {
    let started = app.post("/api/transfer/uploads").token(token).await.assert_ok().json();
    let id = started["snapshot_id"].as_i64().unwrap();
    let batches = format!("/api/transfer/uploads/{id}/batches");

    for items in [
        saved_songs(),
        json!([{ "kind": "saved_album", "position": 0, "name": "Record", "artist_name": "Band & Friend" }]),
        json!([{ "kind": "followed_artist", "position": 0, "name": "Band" }]),
    ] {
        app.post(&batches)
            .token(token)
            .json(json!({ "items": items }))
            .await
            .assert_ok();
    }
    // The phone sends a batch again if it misses the reply, so twice must count once.
    for _ in 0..2 {
        app.post(&batches)
            .token(token)
            .json(json!({ "playlist": playlist(), "items": playlist_songs }))
            .await
            .assert_ok();
    }
    app.post(format!("/api/transfer/uploads/{id}/completion"))
        .token(token)
        .await
        .assert_ok();

    id
}

fn two_playlist_songs() -> Value {
    json!([
        song(0, "Two", None, "playlist_track"),
        song(1, "One", Some("ISRCONE"), "playlist_track"),
    ])
}

fn decode(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = text.bytes();
    while let Some(byte) = rest.next() {
        match byte {
            b'+' => bytes.push(b' '),
            b'%' => {
                let hex = [rest.next().unwrap(), rest.next().unwrap()];
                bytes.push(u8::from_str_radix(std::str::from_utf8(&hex).unwrap(), 16).unwrap());
            }
            byte => bytes.push(byte),
        }
    }
    String::from_utf8(bytes).unwrap()
}

fn param(request: &Request, name: &str) -> String {
    let url = request.url();
    url.split_once('?')
        .map_or("", |(_, query)| query)
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| decode(value))
        .unwrap_or_default()
}

fn found(id: &str, name: &str) -> Value {
    json!({ "id": id, "name": name, "artists": [{ "name": "Artist" }], "album": { "name": "Album" } })
}

fn search(request: &Request) -> Value {
    let query = param(request, "q");
    match (param(request, "type").as_str(), query.as_str()) {
        ("track", "isrc:ISRCONE") => json!({ "tracks": { "items": [found("one", "One")] } }),
        ("track", "isrc:ISRCTHREE") => json!({ "tracks": { "items": [found("three", "Three")] } }),
        ("track", "Two Artist") => json!({ "tracks": { "items": [
            found("live", "Two (Live)"),
            found("two", "Two - Remastered 2011"),
        ] } }),
        ("track", "Missing Artist") => json!({ "tracks": { "items": [found("no", "Something else")] } }),
        ("track", _) => json!({ "tracks": { "items": [] } }),
        ("album", _) => json!({ "albums": { "items": [
            { "id": "record", "name": "Record", "artists": [{ "name": "Band" }] }
        ] } }),
        ("artist", _) => json!({ "artists": { "items": [
            { "id": "tribute", "name": "The Band Tribute" },
            { "id": "band", "name": "band" }
        ] } }),
        other => panic!("unexpected search {other:?}"),
    }
}

fn fake_spotify() -> client::HttpFake {
    client::fake()
        .with("api.spotify.com/v1/search*", |request: &Request| search(request))
        .with("api.spotify.com/v1/me/library*", json!({}))
        .with(
            "api.spotify.com/v1/me/playlists",
            json!({ "id": "made", "name": "Road trip", "uri": "spotify:playlist:made" }),
        )
        .with("api.spotify.com/v1/playlists/made/items", json!({ "snapshot_id": "s" }))
        .prevent_stray_requests()
}

fn requests(http: &client::HttpFake, method: Method, path: &str) -> Vec<Request> {
    http.recorded()
        .into_iter()
        .map(|(request, _)| request)
        .filter(|request| request.method() == method && request.url().contains(path))
        .collect()
}

async fn matches(upload: i64) -> laravel::Result<Vec<(String, String, Option<String>)>> {
    Ok(SnapshotItem::query()
        .filter(SnapshotItem::library_snapshot_id.eq(upload))
        .order_by(SnapshotItem::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|item| (item.kind, item.name, item.match_id))
        .collect())
}

#[laravel::test(app = app_with_spotify)]
async fn an_apple_library_is_looked_up_then_added_without_repeating_anything(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let user = User::factory().create().await?;
    connect(&user, SCOPES).await?;
    let (_, token) = ApiToken::generate_for(&user, "Phone").await?;
    let http = fake_spotify();

    let id = upload(&app, &token, two_playlist_songs()).await;
    assert_eq!(
        SnapshotItem::query().count().await?,
        7,
        "a repeated batch replaces itself"
    );

    // Nothing is added before the user has seen what was found.
    app.post("/library/apple/additions").acting_as(&user).await;
    queue.assert_nothing_pushed();

    app.post("/library/apple/matches")
        .acting_as(&user)
        .await
        .assert_redirect_to("/library");
    app.post("/library/apple/matches").acting_as(&user).await;
    queue.assert_pushed_times::<TransferToSpotify>(1);

    app.job(TransferToSpotify { snapshot_id: id }).await.assert_succeeded();

    let snapshot = LibrarySnapshot::find_or_fail(id).await?;
    assert_eq!(
        snapshot.transfer_status.as_deref(),
        Some("matched"),
        "{:?}",
        snapshot.transfer_note
    );
    let looked_up = matches(id).await?;
    let looked_up: Vec<(&str, &str, &str)> = looked_up
        .iter()
        .map(|(kind, name, found)| (kind.as_str(), name.as_str(), found.as_deref().unwrap()))
        .collect();
    assert_eq!(
        looked_up,
        [
            ("saved_track", "One", "spotify:track:one"),
            ("saved_track", "Two", "spotify:track:two"),
            ("saved_track", "Missing", ""),
            ("saved_album", "Record", "spotify:album:record"),
            ("followed_artist", "Band", "spotify:artist:band"),
            ("playlist_track", "Two", "spotify:track:two"),
            ("playlist_track", "One", "spotify:track:one"),
        ]
    );
    // One (by code), Two (by name), Missing (both ways), the album and the artist. The playlist repeats none.
    assert_eq!(requests(&http, Method::GET, "/search").len(), 6);
    assert!(requests(&http, Method::PUT, "/me/library").is_empty());
    assert!(requests(&http, Method::POST, "/playlists").is_empty());

    app.get("/library").acting_as(&user).await.assert_ok();

    app.post("/library/apple/additions").acting_as(&user).await;
    queue.assert_pushed_times::<TransferToSpotify>(2);
    app.job(TransferToSpotify { snapshot_id: id }).await.assert_succeeded();

    let snapshot = LibrarySnapshot::find_or_fail(id).await?;
    assert_eq!(
        snapshot.transfer_status.as_deref(),
        Some("added"),
        "{:?}",
        snapshot.transfer_note
    );
    let saved: Vec<String> = requests(&http, Method::PUT, "/me/library")
        .iter()
        .map(|request| param(request, "uris"))
        .collect();
    // Songs go in oldest first, so the newest ends up at the top of Spotify's list, as it was in Apple Music.
    assert_eq!(
        saved,
        [
            "spotify:track:two,spotify:track:one",
            "spotify:album:record",
            "spotify:artist:band"
        ]
    );
    let made = requests(&http, Method::POST, "/me/playlists");
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].data()["description"], "Songs for the car");
    assert_eq!(made[0].data()["public"], false);
    let filled = requests(&http, Method::POST, "/playlists/made/items");
    assert_eq!(filled.len(), 1);
    assert_eq!(
        filled[0].data()["uris"],
        json!(["spotify:track:two", "spotify:track:one"])
    );

    // Uploading again, with one more song, only does what is new.
    let mut songs = two_playlist_songs();
    songs
        .as_array_mut()
        .unwrap()
        .push(song(2, "Three", Some("ISRCTHREE"), "playlist_track"));
    let again = upload(&app, &token, songs).await;

    assert!(
        LibrarySnapshot::find(id).await?.is_none(),
        "the new upload replaces the old"
    );
    assert_eq!(SnapshotPlaylist::query().count().await?, 1);
    let searches = requests(&http, Method::GET, "/search").len();

    app.post("/library/apple/matches").acting_as(&user).await;
    app.job(TransferToSpotify { snapshot_id: again })
        .await
        .assert_succeeded();
    // Three is new. Missing was not found last time, so it is tried once more, both ways.
    assert_eq!(requests(&http, Method::GET, "/search").len(), searches + 3);

    app.post("/library/apple/additions").acting_as(&user).await;
    app.job(TransferToSpotify { snapshot_id: again })
        .await
        .assert_succeeded();

    assert_eq!(
        requests(&http, Method::PUT, "/me/library").len(),
        3,
        "nothing is saved twice"
    );
    assert_eq!(
        requests(&http, Method::POST, "/me/playlists").len(),
        1,
        "no second playlist"
    );
    let filled = requests(&http, Method::POST, "/playlists/made/items");
    assert_eq!(filled.len(), 2);
    assert_eq!(filled[1].data()["uris"], json!(["spotify:track:three"]));

    app.delete("/library/apple")
        .acting_as(&user)
        .await
        .assert_redirect_to("/library");
    assert_eq!(LibrarySnapshot::query().count().await?, 0);
    assert_eq!(SnapshotItem::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn a_long_rate_limit_puts_the_job_back_until_spotify_says(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let user = User::factory().create().await?;
    connect(&user, SCOPES).await?;
    let (_, token) = ApiToken::generate_for(&user, "Phone").await?;
    let http = client::fake().with(
        "api.spotify.com/v1/search*",
        client::response().status(429).header("retry-after", "3600"),
    );
    let id = upload(&app, &token, two_playlist_songs()).await;
    app.post("/library/apple/matches").acting_as(&user).await;

    app.job(TransferToSpotify { snapshot_id: id })
        .await
        .assert_released_after(3600.seconds());

    let snapshot = LibrarySnapshot::find_or_fail(id).await?;
    assert_eq!(snapshot.transfer_status.as_deref(), Some("matching"));
    assert!(snapshot.transfer_resumes_at.is_some());
    assert_eq!(
        requests(&http, Method::GET, "/search").len(),
        1,
        "a long wait is not retried"
    );

    // It is still in hand, so pressing again adds no second job.
    app.post("/library/apple/matches").acting_as(&user).await;
    queue.assert_pushed_times::<TransferToSpotify>(1);

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn a_short_rate_limit_is_waited_out(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let user = User::factory().create().await?;
    connect(&user, SCOPES).await?;
    let (_, token) = ApiToken::generate_for(&user, "Phone").await?;
    let _http = client::fake().with(
        "api.spotify.com/v1/search*",
        client::sequence()
            .push(client::response().status(429).header("retry-after", "0"))
            .when_empty(|request: &Request| search(request)),
    );
    let id = upload(&app, &token, two_playlist_songs()).await;
    app.post("/library/apple/matches").acting_as(&user).await;

    app.job(TransferToSpotify { snapshot_id: id }).await.assert_succeeded();

    let snapshot = LibrarySnapshot::find_or_fail(id).await?;
    assert_eq!(
        snapshot.transfer_status.as_deref(),
        Some("matched"),
        "{:?}",
        snapshot.transfer_note
    );

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn a_refusal_from_spotify_stops_and_asks_to_reconnect(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let user = User::factory().create().await?;
    connect(&user, SCOPES).await?;
    let (_, token) = ApiToken::generate_for(&user, "Phone").await?;
    let _http = client::fake().with("api.spotify.com/v1/search*", client::response().status(403));
    let id = upload(&app, &token, two_playlist_songs()).await;
    app.post("/library/apple/matches").acting_as(&user).await;

    app.job(TransferToSpotify { snapshot_id: id }).await.assert_succeeded();

    let snapshot = LibrarySnapshot::find_or_fail(id).await?;
    assert_eq!(snapshot.transfer_status.as_deref(), Some("failed"));
    assert!(snapshot.transfer_note.unwrap().contains("Reconnect"));

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn a_new_upload_waits_while_the_last_one_is_still_being_added(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let user = User::factory().create().await?;
    connect(&user, SCOPES).await?;
    let (_, token) = ApiToken::generate_for(&user, "Phone").await?;
    let _http = fake_spotify();
    let first = upload(&app, &token, two_playlist_songs()).await;
    app.post("/library/apple/matches").acting_as(&user).await;
    app.job(TransferToSpotify { snapshot_id: first })
        .await
        .assert_succeeded();
    app.post("/library/apple/additions").acting_as(&user).await;

    let next = app.post("/api/transfer/uploads").token(&token).await.assert_ok().json()["snapshot_id"]
        .as_i64()
        .unwrap();
    let completion = format!("/api/transfer/uploads/{next}/completion");
    app.post(&completion).token(&token).await.assert_status(409);
    assert!(LibrarySnapshot::find(first).await?.is_some());

    app.job(TransferToSpotify { snapshot_id: first })
        .await
        .assert_succeeded();
    app.post(&completion).token(&token).await.assert_ok();

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn adding_needs_permission_to_change_the_library(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let user = User::factory().create().await?;
    connect(
        &user,
        "user-library-read playlist-modify-private playlist-modify-public",
    )
    .await?;
    let (_, token) = ApiToken::generate_for(&user, "Phone").await?;
    upload(&app, &token, two_playlist_songs()).await;

    app.post("/library/apple/matches")
        .acting_as(&user)
        .await
        .assert_redirect_to("/library");
    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn uploads_are_private_to_their_owner_and_checked(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let other = User::factory().create().await?;
    let (_, token) = ApiToken::generate_for(&owner, "Phone").await?;
    let (_, other_token) = ApiToken::generate_for(&other, "Phone").await?;

    app.post("/api/transfer/uploads").await.assert_unauthorized();

    let id = app.post("/api/transfer/uploads").token(&token).await.assert_ok().json()["snapshot_id"]
        .as_i64()
        .unwrap();
    let batches = format!("/api/transfer/uploads/{id}/batches");
    let completion = format!("/api/transfer/uploads/{id}/completion");
    let songs = json!({ "items": saved_songs() });

    app.post(&batches)
        .token(&other_token)
        .json(songs.clone())
        .await
        .assert_not_found();
    app.post(&completion).token(&other_token).await.assert_not_found();

    let too_many: Vec<Value> = (0..501).map(|i| song(i, "One", None, "saved_track")).collect();
    for bad in [
        json!({ "items": too_many }),
        json!({ "items": [{ "kind": "podcast", "position": 0, "name": "One" }] }),
        json!({ "items": [{ "kind": "saved_track", "position": 0 }] }),
        json!({ "items": [song(0, "One", None, "playlist_track")] }),
        json!({ "playlist": playlist(), "items": saved_songs() }),
    ] {
        app.post(&batches).token(&token).json(bad).await.assert_unprocessable();
    }
    assert_eq!(SnapshotItem::query().count().await?, 0);

    // Until it is complete, nothing shows and Spotify's copy is untouched.
    app.post(&batches).token(&token).json(songs.clone()).await.assert_ok();
    app.get("/api/transfer").token(&token).await.assert_not_found();
    app.post(&completion).token(&token).await.assert_ok();
    app.get("/api/transfer").token(&token).await.assert_not_found();

    // A finished upload takes no more.
    app.post(&batches).token(&token).json(songs).await.assert_not_found();
    app.post(&completion).token(&token).await.assert_not_found();

    Ok(())
}
