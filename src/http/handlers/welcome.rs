use laravel::auth::Auth;
use laravel::config::Section;
use laravel::inertia::{self, props};
use laravel::prelude::*;

use crate::config::services::Rewind;
use crate::http::handlers::dashboard;
use crate::models::User;

pub async fn show(auth: Auth<User>, rewind: Section<Rewind>) -> laravel::Result<Response> {
    if auth.check().await? {
        return Ok(redirect!(dashboard::show).into_response());
    }

    Ok(inertia::render(
        "Welcome",
        props! {
            allow_registration => rewind.allow_registration,
        },
    )
    .into_response())
}
