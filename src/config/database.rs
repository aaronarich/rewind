use laravel::config::database::{ConnectionConfig, Database};
use laravel::config::{self, Env};

#[config::section]
fn database(env: &Env) -> Database {
    let mut database = Database::from_env(env);

    if env.get::<String>("DB_CONNECTION").is_none() {
        database.default = "sqlite".into();
    }

    database
        .add_connection(
            "sqlite",
            ConnectionConfig::new("sqlite://database/database.sqlite?mode=rwc")
                .initialize("PRAGMA journal_mode = WAL; PRAGMA busy_timeout = 5000; PRAGMA synchronous = NORMAL;"),
        )
        .apply_env(env);

    database
}
