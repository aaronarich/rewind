use laravel::auth::Authenticated;
use laravel::config::Section;
use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;

use crate::config::services::Spotify;
use crate::http::handlers::settings;
use crate::jobs::SyncSpotifyConnection;
use crate::models::{SpotifyConnection, User};
use crate::services::spotify;

const STATE_SESSION_KEY: &str = "spotify_oauth_state";

#[laravel::query]
pub struct SpotifyCallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
}

pub async fn redirect(spotify_config: Section<Spotify>, request: Request) -> laravel::Result<Redirect> {
    if !spotify_config.is_configured() {
        inertia::flash("toast", "Spotify credentials are not configured in .env.")?;
        return Ok(redirect!(settings::show));
    }

    let state = laravel::str::random(32);
    request.session()?.put(STATE_SESSION_KEY, &state);

    let url = spotify::authorization_url(&spotify_config, &state)?;

    Ok(Redirect::to(url))
}

pub async fn callback(
    Authenticated(user): Authenticated<User>,
    spotify_config: Section<Spotify>,
    Query(query): Query<SpotifyCallbackQuery>,
    request: Request,
) -> laravel::Result<Redirect> {
    let expected_state: Option<String> = request.session()?.pull(STATE_SESSION_KEY);
    if expected_state.is_none() || expected_state != query.state {
        inertia::flash("toast", "Invalid Spotify OAuth state. Please try again.")?;
        return Ok(redirect!(settings::show));
    }

    if query.error.is_some() {
        inertia::flash("toast", "Spotify authorization was cancelled.")?;
        return Ok(redirect!(settings::show));
    }

    let Some(code) = query.code else {
        inertia::flash("toast", "Missing authorization code from Spotify.")?;
        return Ok(redirect!(settings::show));
    };

    let tokens = match spotify::exchange_code(&spotify_config, &code).await {
        Ok(tokens) => tokens,
        Err(error) => {
            tracing::warn!(user_id = user.id, error = %error, "Spotify token exchange failed");
            inertia::flash("toast", format!("Could not connect Spotify: {error}"))?;
            return Ok(redirect!(settings::show));
        }
    };

    let Some(refresh_token) = tokens.refresh_token else {
        inertia::flash("toast", "Spotify did not return a refresh token; please reconnect.")?;
        return Ok(redirect!(settings::show));
    };

    let profile = match spotify::current_user_profile(&tokens.access_token).await {
        Ok(profile) => profile,
        Err(error) => {
            tracing::warn!(user_id = user.id, error = %error, "Spotify profile lookup failed");
            inertia::flash("toast", format!("Could not read Spotify profile: {error}"))?;
            return Ok(redirect!(settings::show));
        }
    };

    let expires_at = laravel::now().timestamp().plus(tokens.expires_in.max(60).seconds());

    let connection = SpotifyConnection::update_or_create(
        SpotifyConnection::user_id.eq(user.id),
        create!(SpotifyConnection {
            spotify_user_id: Some(profile.id),
            display_name: profile.display_name,
            access_token: tokens.access_token,
            refresh_token,
            expires_at,
            scopes: tokens.scope,
            last_error: None::<String>,
            needs_reauth: false,
            ..
        }),
    )
    .await?;

    SyncSpotifyConnection {
        connection_id: connection.id,
    }
    .dispatch()
    .await?;

    inertia::flash("toast", "Spotify connected! Initial sync queued.")?;

    Ok(redirect!(settings::show))
}

pub async fn sync(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let Some(connection) = SpotifyConnection::first_where(SpotifyConnection::user_id.eq(user.id)).await? else {
        inertia::flash("toast", "No Spotify account is connected.")?;
        return Ok(redirect!(settings::show));
    };

    if connection.needs_reauth {
        inertia::flash(
            "toast",
            "Spotify authorization expired — please reconnect your account.",
        )?;
        return Ok(redirect!(settings::show));
    }

    SyncSpotifyConnection {
        connection_id: connection.id,
    }
    .dispatch()
    .await?;

    inertia::flash("toast", "Spotify sync queued.")?;

    Ok(redirect!(settings::show))
}

pub async fn destroy(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    if let Some(connection) = SpotifyConnection::first_where(SpotifyConnection::user_id.eq(user.id)).await? {
        connection.delete().await?;
    }

    inertia::flash("toast", "Spotify disconnected.")?;

    Ok(redirect!(settings::show))
}
