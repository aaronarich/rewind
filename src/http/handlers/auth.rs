use laravel::auth::Auth;
use laravel::config::Section;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;

use crate::config::services::Rewind;
use crate::http::handlers::dashboard;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct LoginInput {
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
    #[validate(required)]
    pub password: Password,
    #[serde(default)]
    pub remember: bool,
}

#[laravel::input]
#[validate(anyone)]
pub struct RegisterInput {
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, min_length(2), max_length(32), alpha_dash, unique(User::username))]
    pub username: String,
    #[transform(lowercase)]
    #[validate(required, email, unique(User::email))]
    pub email: String,
    #[validate(required, password, confirmed)]
    pub password: Password,
}

#[laravel::auth::page(login)]
pub async fn show_login(rewind: Section<Rewind>) -> Page {
    inertia::render(
        "Auth/Login",
        props! {
            allow_registration => rewind.allow_registration,
        },
    )
}

pub async fn login(auth: Auth<User>, form: ValidRequest<LoginInput>) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(5);
    let key = format!("login:{}|{}", form.email, form.request().ip());

    rate_limit::check(&key, limit).await??;

    if let Err(error) = auth.attempt(&form.email, &form.password).remember(form.remember).await {
        rate_limit::hit(&key, limit).await?;
        return Err(error);
    }

    rate_limit::clear(&key).await?;

    Ok(Redirect::intended(dashboard::show, ()))
}

pub async fn show_register(rewind: Section<Rewind>) -> laravel::Result<Page> {
    if !rewind.allow_registration {
        return Err(laravel::abort(404));
    }

    Ok(inertia::render("Auth/Register", ()))
}

pub async fn register(
    auth: Auth<User>,
    rewind: Section<Rewind>,
    Valid(form): Valid<RegisterInput>,
) -> laravel::Result<Redirect> {
    if !rewind.allow_registration {
        return Err(laravel::abort(404));
    }

    let user = create!(User {
        name: &form.name,
        username: &form.username,
        email: &form.email,
        password: &form.password,
    })
    .await?;

    auth.login(&user).await?;
    inertia::flash("toast", "Welcome to Rewind! Your account is ready.")?;

    Ok(redirect!(dashboard::show))
}

pub async fn logout(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;
    inertia.clear_history();

    Ok(Redirect::to("/"))
}
