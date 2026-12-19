use std::time::Duration;

use laravel::config::session::Session;
use laravel::config::{self, Env};

const DEFAULT_LIFETIME: Duration = Duration::from_secs(90 * 24 * 60 * 60);

#[config::section]
fn session(env: &Env) -> Session {
    let mut session = Session::from_env(env);

    if env.get::<u64>("SESSION_LIFETIME").is_none() {
        session.lifetime = DEFAULT_LIFETIME.into();
    }

    session
}
