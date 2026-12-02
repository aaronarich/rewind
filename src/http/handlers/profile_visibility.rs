use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use crate::http::handlers::settings;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateProfileVisibility {
    #[serde(default)]
    pub public_profile: bool,
}

pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(input): Valid<UpdateProfileVisibility>,
) -> laravel::Result<Redirect> {
    update!(user {
        public_profile: input.public_profile,
    })
    .await?;

    let message = if input.public_profile {
        "Public website API enabled for your profile."
    } else {
        "Public website API disabled for your profile."
    };

    inertia::flash("toast", message)?;

    Ok(redirect!(settings::show))
}
