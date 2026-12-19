use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

fn registration_open_app() -> Application {
    app::testing::configure()
        .with_env("ALLOW_REGISTRATION", "true")
        .create()
}

#[laravel::test]
async fn guests_are_redirected_from_dashboard_to_login(app: Application) {
    app.get("/dashboard").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn registration_is_closed_by_default(app: Application) {
    app.get("/register").await.assert_not_found();

    app.post("/register")
        .form([
            ("name", "Blocked"),
            ("username", "blocked"),
            ("email", "blocked@example.com"),
            ("password", "secret-password-123"),
            ("password_confirmation", "secret-password-123"),
        ])
        .await
        .assert_not_found();
}

#[laravel::test(app = registration_open_app)]
async fn users_can_register_and_view_dashboard_when_enabled(app: Application) -> laravel::Result<()> {
    let response = app
        .post("/register")
        .form([
            ("name", "Aaron"),
            ("username", "AaronDev"),
            ("email", "aaron@example.com"),
            ("password", "secret-password-123"),
            ("password_confirmation", "secret-password-123"),
        ])
        .await;

    response.assert_redirect_to("/dashboard").assert_authenticated();

    app.assert_database_has(
        "users",
        json!({
            "username": "aarondev",
            "email": "aaron@example.com",
        }),
    )
    .await;

    app.get("/dashboard")
        .with_cookies_from(&response)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard");

    Ok(())
}

#[laravel::test]
async fn users_can_log_in_and_log_out(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "secret-password" }).await?;

    let login = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "secret-password")])
        .await;

    login.assert_redirect_to("/dashboard").assert_authenticated_as(&user);

    app.post("/logout")
        .with_cookies_from(&login)
        .await
        .assert_redirect_to("/")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn login_throttles_after_five_failed_attempts_per_forwarded_client_ip(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "correct-password" }).await?;

    for _ in 0..5 {
        app.post("/login")
            .header("x-forwarded-for", "198.51.100.10")
            .form([("email", user.email.as_str()), ("password", "wrong-password")])
            .await
            .assert_redirect();
    }

    // 6th attempt from the same forwarded client IP is locked out with 429.
    app.post("/login")
        .header("x-forwarded-for", "198.51.100.10")
        .form([("email", user.email.as_str()), ("password", "correct-password")])
        .await
        .assert_status(429);

    // The owner signing in from a different client IP behind cloudflared is NOT locked out.
    app.post("/login")
        .header("x-forwarded-for", "203.0.113.42")
        .form([("email", user.email.as_str()), ("password", "correct-password")])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn sessions_last_ninety_days_by_default(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "secret-password" }).await?;

    let login = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "secret-password")])
        .await;

    login.assert_redirect_to("/dashboard").assert_authenticated_as(&user);

    let set_cookie = login
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find(|c| c.starts_with("rewind_session=") || c.contains("_session="))
        .expect("session cookie should be set");
    assert!(
        set_cookie.contains("Max-Age=7776000"),
        "expected 90-day Max-Age=7776000, got: {set_cookie}"
    );

    app.travel(89.days());

    app.get("/dashboard")
        .with_cookies_from(&login)
        .await
        .assert_ok()
        .assert_authenticated_as(&user);

    Ok(())
}
