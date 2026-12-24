use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::http::handlers::{apple_snapshots, library_snapshots};
use crate::models::{LibrarySnapshot, User};

pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    apple_snapshots::start(&user, LibrarySnapshot::MATCHING).await?;

    Ok(redirect!(library_snapshots::show))
}
