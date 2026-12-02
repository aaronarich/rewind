use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

fn registration_closed_app() -> Application {
    app::testing::configure()
        .with_env("ALLOW_REGISTRATION", "false")
        .create()
}

#[laravel::test]
async fn guests_are_redirected_from_dashboard_to_login(app: Application) {
    app.get("/dashboard").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn users_can_register_and_view_dashboard(app: Application) -> laravel::Result<()> {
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

#[laravel::test(app = registration_closed_app)]
async fn registration_returns_404_when_disabled(app: Application) {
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
