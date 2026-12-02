use laravel::testing::prelude::*;

#[laravel::test]
async fn the_api_reports_app_and_laravel_version(app: Application) {
    app.get("/api/version").await.assert_ok().assert_json(json!({
        "app": "rewind",
        "version": env!("CARGO_PKG_VERSION"),
        "laravel": laravel::VERSION,
    }));
}
