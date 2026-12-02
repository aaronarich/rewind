use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::settings;
use crate::models::{ApiToken, ApiTokenPolicy, User};

#[laravel::input]
#[validate(authenticated)]
pub struct StoreApiToken {
    #[validate(required, max_length(100))]
    pub name: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<StoreApiToken>,
) -> laravel::Result<Redirect> {
    let (token, plaintext) = ApiToken::generate_for(&user, input.name).await?;

    inertia::flash(
        "new_token",
        json!({
            "name": token.name,
            "plaintext": plaintext,
        }),
    )?;
    inertia::flash("toast", "API token created.")?;

    Ok(redirect!(settings::show))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, api_token: ApiToken) -> laravel::Result<Redirect> {
    if !user.can(ApiTokenPolicy::delete, &api_token).await? {
        return Err(laravel::abort(404));
    }

    api_token.delete().await?;
    inertia::flash("toast", "API token revoked.")?;

    Ok(redirect!(settings::show))
}
