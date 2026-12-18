use laravel::storage;
use laravel::testing::prelude::*;

#[laravel::test]
async fn cached_covers_are_served_as_immutable_but_pages_are_not(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    disk.put("artwork/ab/abcdef.jpg", &[0xFF, 0xD8, 0xFF, 0xE0][..]).await?;

    app.get("/storage/artwork/ab/abcdef.jpg")
        .await
        .assert_ok()
        .assert_header_contains("cache-control", "immutable");

    // A missing cover must not be cached for a year, or it would stay missing after the backfill finds it.
    app.get("/storage/artwork/ab/missing.jpg")
        .await
        .assert_not_found()
        .assert_header_missing("cache-control");

    let home = app.get("/").await;
    assert!(
        !home.header("cache-control").unwrap_or_default().contains("immutable"),
        "pages must not be cached as immutable"
    );

    Ok(())
}

#[laravel::test]
async fn pwa_manifest_icons_and_service_worker_are_served(app: Application) -> laravel::Result<()> {
    let manifest = app.get("/manifest.webmanifest").await;
    manifest.assert_ok();
    let manifest_json: serde_json::Value = serde_json::from_str(&manifest.text())?;
    assert_eq!(manifest_json["name"], "Rewind");
    assert_eq!(manifest_json["display"], "standalone");
    assert_eq!(manifest_json["theme_color"], "#2732ff");

    for icon_path in ["/apple-touch-icon.png", "/icons/icon-192.png", "/icons/icon-512.png"] {
        let icon = app.get(icon_path).await;
        icon.assert_ok().assert_header_contains("content-type", "image/png");
        assert!(
            icon.text().starts_with("\u{fffd}PNG\r\n\x1a\n"),
            "{icon_path} should be a valid PNG"
        );
    }

    app.get("/sw.js").await.assert_ok();

    let home = app.get("/").await;
    home.assert_ok();
    let html = home.text();
    assert!(html.contains(r#"rel="manifest" href="/manifest.webmanifest""#));
    assert!(html.contains(r#"rel="apple-touch-icon""#));
    assert!(html.contains(r#"name="apple-mobile-web-app-capable""#));

    Ok(())
}
