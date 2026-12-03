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
