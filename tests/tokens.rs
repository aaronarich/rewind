use app::models::{ApiToken, Listen, SpotifyConnection, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn users_can_create_and_revoke_api_tokens(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/settings/tokens")
        .acting_as(&user)
        .form([("name", "Web Scrobbler")])
        .await
        .assert_redirect_to("/settings");

    let token = ApiToken::first_where(ApiToken::user_id.eq(user.id))
        .await?
        .expect("token should exist");

    assert_eq!(token.name, "Web Scrobbler");
    assert!(token.token_prefix.starts_with("rw_"));
    assert_eq!(token.token_hash.len(), 64);

    app.delete(format!("/settings/tokens/{}", token.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/settings");

    app.assert_model_missing(&token).await;

    Ok(())
}

#[laravel::test]
async fn settings_page_never_exposes_token_hashes_or_spotify_secrets(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (_token, _) = ApiToken::generate_for(&user, "Secret Token").await?;

    create!(SpotifyConnection {
        user: &user,
        spotify_user_id: Some("sp-user"),
        display_name: Some("Aaron"),
        access_token: "super-secret-access-token",
        refresh_token: "super-secret-refresh-token",
        expires_at: laravel::now().timestamp().plus(1.hour()),
    })
    .await?;

    let page = app.get("/settings").acting_as(&user).await.assert_ok().assert_inertia();

    page.component("Settings")
        .has_count("tokens", 1)
        .missing("tokens.0.token_hash")
        .missing("spotify.access_token")
        .missing("spotify.refresh_token")
        .equals("spotify.connected", true)
        .equals("public_profile", true);

    Ok(())
}

#[laravel::test]
async fn users_cannot_revoke_another_users_token_or_delete_their_listens(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let intruder = User::factory().create().await?;
    let (token, _) = ApiToken::generate_for(&owner, "Owner Token").await?;
    let listen = create!(Listen::factory() { user: &owner }).await?;

    app.delete(format!("/settings/tokens/{}", token.id))
        .acting_as(&intruder)
        .await
        .assert_not_found();

    app.delete(format!("/listens/{}", listen.id))
        .acting_as(&intruder)
        .await
        .assert_not_found();

    app.assert_model_exists(&token).await;
    app.assert_model_exists(&listen).await;

    Ok(())
}
