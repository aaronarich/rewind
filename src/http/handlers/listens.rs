use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::models::{Listen, ListenPolicy, User};

pub async fn destroy(Authenticated(user): Authenticated<User>, listen: Listen) -> laravel::Result<Redirect> {
    if !user.can(ListenPolicy::delete, &listen).await? {
        return Err(laravel::abort(404));
    }

    listen.delete().await?;
    inertia::flash("toast", "Scrobble removed from history.")?;

    Ok(Redirect::back())
}
