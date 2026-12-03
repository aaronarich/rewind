use app::jobs::BackfillArtwork;
use app::models::{Artwork, Listen, User};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::{cache, storage};

const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F'];
const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

async fn listen(user: &User, artist: &str, release: Option<&str>, track: &str) -> laravel::Result<Listen> {
    create!(Listen::factory() {
        user,
        artist_name: artist,
        track_name: track,
        release_name: release,
        source: "lastfm_import",
    })
    .await
}

fn release_groups(groups: &[(&str, &str, &str)]) -> serde_json::Value {
    let groups: Vec<_> = groups
        .iter()
        .map(|(id, artist, title)| {
            json!({
                "id": id,
                "title": title,
                "artist-credit": [{ "name": artist, "artist": { "name": artist } }],
            })
        })
        .collect();

    json!({ "release-groups": groups })
}

fn itunes_albums(albums: &[(&str, &str, &str)]) -> serde_json::Value {
    let results: Vec<_> = albums
        .iter()
        .map(|(artist, title, artwork_url)| {
            json!({
                "artistName": artist,
                "collectionName": title,
                "artworkUrl100": artwork_url,
            })
        })
        .collect();

    json!({ "resultCount": results.len(), "results": results })
}

fn artwork_path(artist: &str, release: &str, extension: &str) -> String {
    let key = Artwork::key_for(artist, release);

    format!("artwork/{}/{key}.{extension}", &key[..2])
}

async fn artwork_urls(user: &User) -> laravel::Result<Vec<(String, Option<String>)>> {
    Ok(Listen::query()
        .filter(Listen::user_id.eq(user.id))
        .order_by(Listen::track_name.asc())
        .get()
        .await?
        .into_iter()
        .map(|listen| (listen.track_name, listen.artwork_url))
        .collect())
}

#[laravel::test]
async fn backfill_caches_cover_art_archive_artwork_and_links_every_matching_listen(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let user = User::factory().create().await?;

    listen(&user, "Radiohead", Some("Kid A"), "1 Idioteque").await?;
    listen(&user, "Radiohead", Some("Kid A"), "2 Optimistic").await?;
    listen(&user, "radiohead", Some("kid a"), "3 Lowercase Scrobble").await?;
    listen(&user, "Radiohead", None, "4 No Release").await?;
    create!(Listen::factory() {
        user: &user,
        artist_name: "Radiohead",
        track_name: "5 Already Has Art",
        release_name: Some("Kid A"),
        artwork_url: Some("https://custom.example/kid-a.jpg"),
    })
    .await?;

    let http = client::fake()
        .with(
            "musicbrainz.org/ws/2/release-group*",
            release_groups(&[
                ("mbid-mnesia", "Radiohead", "KID A MNESIA"),
                ("mbid-tribute", "Radiohead Tribute Band", "Kid A"),
                ("mbid-kid-a", "Radiohead", "Kid A"),
            ]),
        )
        .with(
            "coverartarchive.org/release-group/mbid-kid-a/front-500",
            client::response().header("content-type", "image/jpeg").body(JPEG),
        )
        .prevent_stray_requests();

    app.job(BackfillArtwork).await.assert_succeeded();

    let path = artwork_path("Radiohead", "Kid A", "jpg");
    disk.assert_contents(&path, JPEG).await;

    let artwork = Artwork::query().sole().await?;
    assert_eq!(artwork.release_key, Artwork::key_for("Radiohead", "Kid A"));
    assert_eq!(artwork.path.as_deref(), Some(path.as_str()));
    assert_eq!(artwork.source.as_deref(), Some("coverartarchive"));

    let cached_url = storage::disk("public")?.url(&path).await?;
    assert!(cached_url.ends_with(&path), "unexpected artwork URL: {cached_url}");
    assert_eq!(
        artwork_urls(&user).await?,
        vec![
            ("1 Idioteque".to_owned(), Some(cached_url.clone())),
            ("2 Optimistic".to_owned(), Some(cached_url.clone())),
            ("3 Lowercase Scrobble".to_owned(), Some(cached_url)),
            ("4 No Release".to_owned(), None),
            (
                "5 Already Has Art".to_owned(),
                Some("https://custom.example/kid-a.jpg".to_owned())
            ),
        ]
    );

    // One search covers both spellings of the release, and it identifies the app to MusicBrainz.
    http.assert_sent_count(2);
    http.assert_sent(|request| {
        request.url().contains("musicbrainz.org")
            && request.url().contains("fmt=json")
            && request
                .header("user-agent")
                .is_some_and(|agent| agent.starts_with("Rewind/"))
    });

    Ok(())
}

#[laravel::test]
async fn backfill_falls_back_to_itunes_when_the_cover_art_archive_has_no_image(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let user = User::factory().create().await?;

    listen(&user, "Björk", Some("Homogenic (Deluxe Edition)"), "Jóga").await?;
    listen(&user, "Burial", Some("Untrue"), "Archangel").await?;

    let http = client::fake()
        .with(
            "musicbrainz.org/*Homogenic*",
            release_groups(&[("mbid-homogenic", "Björk", "Homogenic")]),
        )
        .with("musicbrainz.org/*Untrue*", release_groups(&[]))
        .with("coverartarchive.org/release-group/mbid-homogenic/front-500", 404)
        .with(
            "itunes.apple.com/search*Homogenic*",
            itunes_albums(&[
                ("Björk", "Homogenic Live", "https://img.example/live/100x100bb.jpg"),
                ("Bjork", "Homogenic", "https://img.example/homogenic/100x100bb.jpg"),
            ]),
        )
        .with(
            "itunes.apple.com/search*Untrue*",
            itunes_albums(&[("Burial", "Untrue - EP", "https://img.example/untrue/100x100bb.jpg")]),
        )
        .with("img.example/homogenic/600x600bb.jpg", client::response().body(PNG))
        .with("img.example/untrue/600x600bb.jpg", client::response().body(JPEG))
        .prevent_stray_requests();

    app.job(BackfillArtwork).await.assert_succeeded();

    disk.assert_contents(&artwork_path("Björk", "Homogenic (Deluxe Edition)", "png"), PNG)
        .await;
    disk.assert_contents(&artwork_path("Burial", "Untrue", "jpg"), JPEG)
        .await;

    let sources: Vec<Option<String>> = Artwork::query().get().await?.into_iter().map(|a| a.source).collect();
    assert_eq!(sources, vec![Some("itunes".to_owned()), Some("itunes".to_owned())]);
    assert!(artwork_urls(&user).await?.iter().all(|(_, url)| url.is_some()));

    // The search drops the edition qualifier, which MusicBrainz would otherwise treat as part of the title.
    http.assert_not_sent(|request| request.url().contains("Deluxe"));

    Ok(())
}

#[laravel::test]
async fn backfill_remembers_releases_without_artwork_and_rechecks_them_after_a_month(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    listen(&user, "Bedroom Artist", Some("Unreleased Demos"), "Demo 1").await?;

    let http = client::fake()
        .with(
            "musicbrainz.org/*",
            release_groups(&[("mbid-other", "Bedroom Artist", "Released Demos")]),
        )
        .with(
            "itunes.apple.com/*",
            client::sequence()
                .push(itunes_albums(&[]))
                .push(itunes_albums(&[]))
                .push(itunes_albums(&[(
                    "Bedroom Artist",
                    "Unreleased Demos",
                    "https://img.example/demos/100x100bb.jpg",
                )])),
        )
        .with("img.example/demos/600x600bb.jpg", client::response().body(JPEG))
        .prevent_stray_requests();

    app.job(BackfillArtwork).await.assert_succeeded();

    let artwork = Artwork::query().sole().await?;
    assert_eq!(artwork.path, None);
    assert_eq!(artwork_urls(&user).await?, vec![("Demo 1".to_owned(), None)]);
    http.assert_sent_count(2);

    // A recent miss isn't looked up again...
    app.job(BackfillArtwork).await.assert_succeeded();
    http.assert_sent_count(2);

    // ...unless asked to...
    app.command("rewind:backfill-artwork --retry-missing")
        .await
        .assert_successful()
        .assert_error_output_contains("0 found, 1 missing, 0 failed");
    http.assert_sent_count(4);

    // ...or once the miss is a month old, by which time the release may have been added.
    app.travel(31.days());
    app.job(BackfillArtwork).await.assert_succeeded();

    let path = artwork_path("Bedroom Artist", "Unreleased Demos", "jpg");
    disk.assert_exists(&path).await;
    assert_eq!(Artwork::query().sole().await?.path.as_deref(), Some(path.as_str()));
    assert!(artwork_urls(&user).await?[0].1.is_some());

    Ok(())
}

#[laravel::test]
async fn backfill_rejects_downloads_that_are_not_images(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    listen(&user, "Portishead", Some("Dummy"), "Roads").await?;

    let _http = client::fake()
        .with(
            "musicbrainz.org/*",
            release_groups(&[("mbid-dummy", "Portishead", "Dummy")]),
        )
        .with(
            "coverartarchive.org/*",
            "<html><body>Service temporarily unavailable</body></html>",
        )
        .with("itunes.apple.com/*", itunes_albums(&[]))
        .prevent_stray_requests();

    app.job(BackfillArtwork).await.assert_succeeded();

    disk.assert_missing(&artwork_path("Portishead", "Dummy", "jpg")).await;
    assert_eq!(Artwork::query().sole().await?.path, None);
    assert_eq!(artwork_urls(&user).await?, vec![("Roads".to_owned(), None)]);

    Ok(())
}

#[laravel::test]
async fn backfill_links_new_listens_to_cached_artwork_without_another_lookup(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let path = artwork_path("Boards of Canada", "Geogaddi", "jpg");

    create!(Artwork {
        release_key: Artwork::key_for("Boards of Canada", "Geogaddi"),
        artist_name: "Boards of Canada",
        release_name: "Geogaddi",
        path: Some(path.as_str()),
        source: Some("coverartarchive"),
        checked_at: laravel::now(),
    })
    .await?;
    listen(&user, "Boards of Canada", Some("Geogaddi"), "1969").await?;

    let http = client::fake().prevent_stray_requests();

    app.command("rewind:backfill-artwork")
        .await
        .assert_successful()
        .assert_error_output_contains("updated 1 listens");

    http.assert_nothing_sent();
    let urls = artwork_urls(&user).await?;
    assert!(urls[0].1.as_deref().is_some_and(|url| url.ends_with(&path)));

    Ok(())
}

#[laravel::test]
async fn backfill_command_looks_up_the_most_played_releases_first_up_to_its_limit(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;

    listen(&user, "Autechre", Some("Amber"), "Foil").await?;
    listen(&user, "Aphex Twin", Some("Drukqs"), "Avril 14th").await?;
    listen(&user, "Aphex Twin", Some("Drukqs"), "Vordhosbn").await?;
    listen(&user, "Plaid", Some("Rest Proof Clockwork"), "Dang Spot").await?;

    let http = client::fake()
        .with(
            "musicbrainz.org/*Drukqs*",
            release_groups(&[("mbid-drukqs", "Aphex Twin", "Drukqs")]),
        )
        .with(
            "coverartarchive.org/release-group/mbid-drukqs/front-500",
            client::response().body(JPEG),
        )
        .prevent_stray_requests();

    app.command("rewind:backfill-artwork --limit 1 -v")
        .await
        .assert_successful()
        .assert_error_output_contains("[1/1] Aphex Twin — Drukqs: found on coverartarchive")
        .assert_error_output_contains("Looked up 1 releases (1 found, 0 missing, 0 failed) and updated 2 listens.")
        .assert_error_output_contains("2 releases are left for a later run.");

    http.assert_sent_count(2);
    app.assert_database_count("artworks", 1).await;

    Ok(())
}

#[laravel::test]
async fn backfill_leaves_failed_lookups_unrecorded_and_stops_after_repeated_failures(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;

    for number in 1..=7 {
        listen(
            &user,
            "Artist",
            Some(&format!("Album {number}")),
            &format!("Track {number}"),
        )
        .await?;
    }

    let http = client::fake().with("musicbrainz.org/*", 503).prevent_stray_requests();

    app.job(BackfillArtwork).await.assert_failed();

    // Five releases were tried five times each before giving up on the remaining two.
    http.assert_sent_count(25);
    app.assert_database_count("artworks", 0).await;
    assert!(artwork_urls(&user).await?.iter().all(|(_, url)| url.is_none()));

    Ok(())
}

#[laravel::test]
async fn backfill_does_nothing_while_another_backfill_is_running(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    listen(&user, "Radiohead", Some("Amnesiac"), "Pyramid Song").await?;

    let http = client::fake().prevent_stray_requests();
    let running = cache::lock("artwork-backfill", 10.minutes())?;
    assert!(running.acquire().await?);

    app.command("rewind:backfill-artwork")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("already running");
    app.job(BackfillArtwork).await.assert_succeeded();

    http.assert_nothing_sent();
    app.assert_database_count("artworks", 0).await;

    Ok(())
}

fn app_with_spotify() -> Application {
    app::testing::configure()
        .with_envs([
            ("SPOTIFY_CLIENT_ID", "test-client-id"),
            ("SPOTIFY_CLIENT_SECRET", "test-client-secret"),
        ])
        .create()
}

fn spotify_albums(albums: &[(&str, &str, &str)]) -> serde_json::Value {
    let items: Vec<_> = albums
        .iter()
        .map(|(artist, name, image_url)| {
            json!({
                "name": name,
                "artists": [{ "name": artist }],
                "images": [
                    { "url": image_url, "width": 640, "height": 640 },
                    { "url": "https://i.scdn.co/image/small", "width": 64, "height": 64 },
                ],
            })
        })
        .collect();

    json!({ "albums": { "items": items } })
}

#[laravel::test(app = app_with_spotify)]
async fn backfill_falls_back_to_spotify_when_configured_and_reuses_one_app_token(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let user = User::factory().create().await?;

    listen(&user, "Hovvdy", Some("Billboard"), "Petal").await?;
    listen(&user, "Hovvdy", Some("Taster"), "Problem").await?;

    let http = client::fake()
        .with("musicbrainz.org/*", release_groups(&[]))
        .with("itunes.apple.com/*", itunes_albums(&[]))
        .with(
            "accounts.spotify.com/api/token",
            json!({ "access_token": "app-token", "token_type": "Bearer", "expires_in": 3600 }),
        )
        .with(
            "api.spotify.com/v1/search*Billboard*",
            spotify_albums(&[
                ("Hovvdy Tribute", "Billboard", "https://i.scdn.co/image/tribute"),
                ("Hovvdy", "Billboard", "https://i.scdn.co/image/billboard"),
            ]),
        )
        .with(
            "api.spotify.com/v1/search*Taster*",
            spotify_albums(&[("Hovvdy", "Taster", "https://i.scdn.co/image/taster")]),
        )
        .with("i.scdn.co/image/billboard", client::response().body(JPEG))
        .with("i.scdn.co/image/taster", client::response().body(PNG))
        .prevent_stray_requests();

    app.job(BackfillArtwork).await.assert_succeeded();

    disk.assert_contents(&artwork_path("Hovvdy", "Billboard", "jpg"), JPEG)
        .await;
    disk.assert_contents(&artwork_path("Hovvdy", "Taster", "png"), PNG)
        .await;

    let sources: Vec<Option<String>> = Artwork::query().get().await?.into_iter().map(|a| a.source).collect();
    assert_eq!(sources, vec![Some("spotify".to_owned()), Some("spotify".to_owned())]);
    assert!(artwork_urls(&user).await?.iter().all(|(_, url)| url.is_some()));

    let token_requests: Vec<_> = http
        .recorded()
        .into_iter()
        .filter(|(request, _)| request.url().contains("accounts.spotify.com"))
        .collect();
    assert_eq!(token_requests.len(), 1, "the app token should be reused across lookups");
    assert_eq!(token_requests[0].0.data()["grant_type"], "client_credentials");

    http.assert_sent(|request| {
        request.url().contains("api.spotify.com/v1/search")
            && request.url().contains("type=album")
            && request.has_header("authorization", "Bearer app-token")
    });

    Ok(())
}

#[laravel::test]
async fn backfill_mirrors_existing_spotify_cdn_listens_and_prefers_300px_variant(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let user = User::factory().create().await?;

    // Release 1: has a 640px Spotify CDN URL and a second listen with no artwork.
    create!(Listen::factory() {
        user: &user,
        artist_name: "Radiohead",
        track_name: "1 Reckoner",
        release_name: Some("In Rainbows"),
        source: "spotify",
        artwork_url: Some("https://i.scdn.co/image/ab67616d0000b273aaaaaaaa"),
    })
    .await?;
    listen(&user, "Radiohead", Some("In Rainbows"), "2 Nude").await?;

    // Release 2: 300px variant returns 404, so it falls back to the stored 640px URL.
    create!(Listen::factory() {
        user: &user,
        artist_name: "Burial",
        track_name: "3 Archangel",
        release_name: Some("Untrue"),
        source: "spotify",
        artwork_url: Some("https://i.scdn.co/image/ab67616d0000b273bbbbbbbb"),
    })
    .await?;

    // Release 3: already cached locally in artworks, so the Spotify CDN listen links without HTTP.
    let cached_path = artwork_path("Boards of Canada", "Geogaddi", "jpg");
    create!(Artwork {
        release_key: Artwork::key_for("Boards of Canada", "Geogaddi"),
        artist_name: "Boards of Canada",
        release_name: "Geogaddi",
        path: Some(cached_path.as_str()),
        source: Some("coverartarchive"),
        checked_at: laravel::now(),
    })
    .await?;
    create!(Listen::factory() {
        user: &user,
        artist_name: "Boards of Canada",
        track_name: "4 Music Is Math",
        release_name: Some("Geogaddi"),
        source: "spotify",
        artwork_url: Some("https://i.scdn.co/image/ab67616d0000b273cccccccc"),
    })
    .await?;

    let http = client::fake()
        .with(
            "i.scdn.co/image/ab67616d00001e02aaaaaaaa",
            client::response().body(JPEG),
        )
        .with("i.scdn.co/image/ab67616d00001e02bbbbbbbb", 404)
        .with("i.scdn.co/image/ab67616d0000b273bbbbbbbb", client::response().body(PNG))
        .prevent_stray_requests();

    app.job(BackfillArtwork).await.assert_succeeded();

    let in_rainbows_path = artwork_path("Radiohead", "In Rainbows", "jpg");
    let untrue_path = artwork_path("Burial", "Untrue", "png");
    disk.assert_contents(&in_rainbows_path, JPEG).await;
    disk.assert_contents(&untrue_path, PNG).await;

    let in_rainbows_url = storage::disk("public")?.url(&in_rainbows_path).await?;
    let untrue_url = storage::disk("public")?.url(&untrue_path).await?;
    let geogaddi_url = storage::disk("public")?.url(&cached_path).await?;

    assert_eq!(
        artwork_urls(&user).await?,
        vec![
            ("1 Reckoner".to_owned(), Some(in_rainbows_url.clone())),
            ("2 Nude".to_owned(), Some(in_rainbows_url)),
            ("3 Archangel".to_owned(), Some(untrue_url)),
            ("4 Music Is Math".to_owned(), Some(geogaddi_url)),
        ]
    );

    // No MusicBrainz or iTunes lookups needed; only the 3 Spotify CDN requests ran.
    http.assert_sent_count(3);

    Ok(())
}

#[laravel::test(app = app_with_spotify)]
async fn backfill_carries_on_without_spotify_once_it_is_rate_limited(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let user = User::factory().create().await?;

    for number in 1..=7 {
        listen(
            &user,
            "Artist",
            Some(&format!("Album {number}")),
            &format!("Track {number}"),
        )
        .await?;
    }
    listen(&user, "Hovvdy", Some("Taster"), "Problem").await?;

    let http = client::fake()
        .with(
            "itunes.apple.com/*term=Hovvdy*",
            itunes_albums(&[("Hovvdy", "Taster", "https://itunes.test/taster/100x100bb.jpg")]),
        )
        .with("itunes.test/taster/*", client::response().body(JPEG))
        .with("musicbrainz.org/*", release_groups(&[]))
        .with("itunes.apple.com/*", itunes_albums(&[]))
        .with(
            "accounts.spotify.com/api/token",
            json!({ "access_token": "app-token", "token_type": "Bearer", "expires_in": 3600 }),
        )
        .with(
            "api.spotify.com/*",
            client::response().status(429).header("retry-after", "28765"),
        )
        .prevent_stray_requests();

    app.command("rewind:backfill-artwork -v")
        .await
        .assert_successful()
        .assert_error_output_contains("skipped while Spotify is rate limited")
        .assert_error_output_contains(
            "Looked up 8 releases (1 found, 0 missing, 0 failed, 7 skipped while Spotify was rate limited)",
        );

    // The other sources still answer, and what only Spotify could have had is left for a later run.
    disk.assert_contents(&artwork_path("Hovvdy", "Taster", "jpg"), JPEG)
        .await;
    app.assert_database_count("artworks", 1).await;

    let spotify_searches = http
        .recorded()
        .into_iter()
        .filter(|(request, _)| request.url().contains("api.spotify.com"))
        .count();
    assert_eq!(
        spotify_searches, 1,
        "a 429 should not be retried, and Spotify is left alone after it"
    );

    // The lockout Spotify asked for outlives the run, so the next one stays away too.
    assert!(cache::has("spotify-catalog-rate-limited").await?);
    let spotify_requests = || {
        http.recorded()
            .into_iter()
            .filter(|(request, _)| request.url().contains("api.spotify.com"))
            .count()
    };

    app.travel(7.hours());
    app.command("rewind:backfill-artwork").await.assert_successful();
    assert_eq!(spotify_requests(), 1);

    app.travel(2.hours());
    app.command("rewind:backfill-artwork").await.assert_successful();
    assert_eq!(
        spotify_requests(),
        2,
        "Spotify should be asked again once the lockout has passed"
    );

    Ok(())
}

fn app_with_a_spotify_budget_of_one() -> Application {
    app::testing::configure()
        .with_envs([
            ("SPOTIFY_CLIENT_ID", "test-client-id"),
            ("SPOTIFY_CLIENT_SECRET", "test-client-secret"),
            ("SPOTIFY_CATALOG_DAILY_LIMIT", "1"),
        ])
        .create()
}

#[laravel::test(app = app_with_a_spotify_budget_of_one)]
async fn backfill_stops_asking_spotify_once_the_daily_budget_is_spent(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;

    listen(&user, "Hovvdy", Some("Billboard"), "Petal").await?;
    listen(&user, "Hovvdy", Some("Taster"), "Problem").await?;

    let http = client::fake()
        .with("musicbrainz.org/*", release_groups(&[]))
        .with("itunes.apple.com/*", itunes_albums(&[]))
        .with(
            "accounts.spotify.com/api/token",
            json!({ "access_token": "app-token", "token_type": "Bearer", "expires_in": 3600 }),
        )
        .with("api.spotify.com/v1/search*", spotify_albums(&[]))
        .prevent_stray_requests();

    app.command("rewind:backfill-artwork -v")
        .await
        .assert_successful()
        .assert_error_output_contains(
            "Looked up 2 releases (0 found, 1 missing, 0 failed, 1 skipped while Spotify was rate limited)",
        );

    let spotify_searches = http
        .recorded()
        .into_iter()
        .filter(|(request, _)| request.url().contains("api.spotify.com"))
        .count();
    assert_eq!(spotify_searches, 1);
    // Only the release Spotify answered for is recorded as missing.
    app.assert_database_count("artworks", 1).await;

    Ok(())
}
