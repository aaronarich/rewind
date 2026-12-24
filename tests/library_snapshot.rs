use app::jobs::SnapshotLibrary;
use app::models::{ApiToken, LibrarySnapshot, SnapshotItem, SnapshotPlaylist, SpotifyConnection, User};
use laravel::http::client;
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;

const SCOPES: &str = "user-library-read user-follow-read playlist-read-private";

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

fn track(id: &str, name: &str) -> serde_json::Value {
    json!({
        "id": id,
        "type": "track",
        "name": name,
        "artists": [{ "name": "Artist" }],
        "album": { "name": "Album" },
        "external_ids": { "isrc": format!("ISRC{id}") }
    })
}

#[laravel::test(app = app_with_spotify)]
async fn a_snapshot_copies_the_library_and_the_playlists_spotify_will_show(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    connect(&user, SCOPES).await?;
    let snapshot = create!(LibrarySnapshot {
        user_id: user.id,
        status: LibrarySnapshot::RUNNING,
    })
    .await?;

    let http = client::fake()
        .with(
            "api.spotify.com/v1/me/tracks?limit=50&offset=0",
            json!({ "next": "more", "items": [{ "added_at": "2026-01-01T00:00:00Z", "track": track("1", "One") }] }),
        )
        .with(
            "api.spotify.com/v1/me/tracks?limit=50&offset=50",
            json!({ "next": null, "items": [{ "track": track("2", "Two") }, { "track": null }] }),
        )
        .with(
            "api.spotify.com/v1/me/albums*",
            json!({ "next": null, "items": [{ "album": { "id": "a", "name": "Record", "artists": [{ "name": "Band" }] } }] }),
        )
        .with(
            "api.spotify.com/v1/me/following*",
            json!({ "artists": { "next": null, "items": [{ "id": "x", "name": "Band" }] } }),
        )
        .with(
            "api.spotify.com/v1/me/playlists*",
            json!({ "next": null, "items": [
                { "id": "mine", "name": "Road trip", "owner": { "id": "me" }, "items": { "total": 3 } },
                { "id": "theirs", "name": "Followed mix", "owner": { "id": "someone" }, "tracks": { "total": 9 } }
            ] }),
        )
        .with(
            "api.spotify.com/v1/playlists/mine/items*",
            json!({ "next": null, "items": [
                { "item": track("3", "Three") },
                { "track": track("4", "Four") },
                { "item": { "type": "episode", "name": "A podcast" } }
            ] }),
        );

    app.job(SnapshotLibrary {
        snapshot_id: snapshot.id,
    })
    .await
    .assert_succeeded();

    let snapshot = LibrarySnapshot::find_or_fail(snapshot.id).await?;
    assert_eq!(snapshot.status, "complete", "{:?}", snapshot.error);

    let items = SnapshotItem::query().order_by(SnapshotItem::id.asc()).get().await?;
    let found: Vec<(&str, &str)> = items.iter().map(|i| (i.kind.as_str(), i.name.as_str())).collect();
    assert_eq!(
        found,
        [
            ("saved_track", "One"),
            ("saved_track", "Two"),
            ("saved_album", "Record"),
            ("followed_artist", "Band"),
            ("playlist_track", "Three"),
            ("playlist_track", "Four"),
        ]
    );
    assert_eq!(items[0].isrc.as_deref(), Some("ISRC1"));

    let playlists = SnapshotPlaylist::query()
        .order_by(SnapshotPlaylist::id.asc())
        .get()
        .await?;
    assert!(playlists[0].readable);
    assert!(!playlists[1].readable);
    assert_eq!(playlists[1].reported_total, 9);
    assert!(
        !http
            .recorded()
            .iter()
            .any(|(request, _)| request.url().contains("playlists/theirs"))
    );

    app.get("/library").acting_as(&user).await.assert_ok();

    app.delete("/library/snapshot")
        .acting_as(&user)
        .await
        .assert_redirect_to("/library");
    assert_eq!(
        SnapshotItem::query().count().await?,
        0,
        "discarding removes every copied item"
    );

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn a_spotify_error_marks_the_snapshot_failed(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    connect(&user, SCOPES).await?;
    let snapshot = create!(LibrarySnapshot {
        user_id: user.id,
        status: LibrarySnapshot::RUNNING,
    })
    .await?;
    let _http = client::fake().with("api.spotify.com/v1/me/tracks*", client::response().status(403));

    app.job(SnapshotLibrary {
        snapshot_id: snapshot.id,
    })
    .await
    .assert_succeeded();

    let snapshot = LibrarySnapshot::find_or_fail(snapshot.id).await?;
    assert_eq!(snapshot.status, "failed");
    assert!(snapshot.error.is_some());

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn starting_a_snapshot_needs_library_access_and_runs_one_at_a_time(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let user = User::factory().create().await?;
    let connection = connect(&user, "user-read-recently-played").await?;

    app.post("/library/snapshot")
        .acting_as(&user)
        .await
        .assert_redirect_to("/library");
    queue.assert_nothing_pushed();

    connection.delete().await?;
    connect(&user, SCOPES).await?;

    app.post("/library/snapshot")
        .acting_as(&user)
        .await
        .assert_redirect_to("/library");
    app.post("/library/snapshot")
        .acting_as(&user)
        .await
        .assert_redirect_to("/library");
    queue.assert_pushed_times::<SnapshotLibrary>(1);

    Ok(())
}

#[laravel::test]
async fn the_transfer_api_serves_only_the_token_owners_finished_snapshot(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let other = User::factory().create().await?;
    let (_, token) = ApiToken::generate_for(&owner, "Phone").await?;
    let (_, other_token) = ApiToken::generate_for(&other, "Phone").await?;

    let snapshot = create!(LibrarySnapshot {
        user_id: owner.id,
        status: LibrarySnapshot::COMPLETE,
    })
    .await?;
    for (position, name) in ["One", "Two"].into_iter().enumerate() {
        create!(SnapshotItem {
            library_snapshot_id: snapshot.id,
            kind: SnapshotItem::SAVED_TRACK,
            position: position as i64,
            name,
        })
        .await?;
    }

    app.get("/api/transfer").await.assert_unauthorized();
    app.get("/api/transfer").token(&other_token).await.assert_not_found();

    app.get("/api/transfer").token(&token).await.assert_ok();

    let first = app
        .get("/api/transfer/items?limit=1")
        .token(&token)
        .await
        .assert_ok()
        .json();
    assert_eq!(first["items"][0]["name"], "One");
    assert_eq!(first["has_more"], true);

    let next = app
        .get(format!("/api/transfer/items?after_id={}", first["next_after_id"]))
        .token(&token)
        .await
        .assert_ok()
        .json();
    assert_eq!(next["items"][0]["name"], "Two");
    assert_eq!(next["has_more"], false);

    Ok(())
}
