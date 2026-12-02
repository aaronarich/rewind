use laravel::console::{Console, command};
use laravel::model::create;

use crate::models::User;

/// Create a Rewind user account from the CLI (recommended when ALLOW_REGISTRATION=false).
#[command("rewind:create-user")]
pub async fn create_user(
    /// Display name for the account.
    name: String,
    /// Public username (lowercase letters, numbers, hyphens, underscores).
    username: String,
    /// Email address used to sign in.
    email: String,
    /// Password (prompts interactively if omitted).
    #[arg(long)]
    password: Option<String>,
    /// Keep public website API endpoints disabled for this account.
    #[arg(long)]
    private: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let username = username.trim().to_lowercase();
    let email = email.trim().to_lowercase();

    if username.len() < 2
        || username.len() > 32
        || !username
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        console.error("Username must be 2–32 characters using only letters, numbers, hyphens, or underscores.");
        return Ok(1);
    }

    if User::query().filter(User::username.eq(&username)).exists().await? {
        console.error(format!("Username `@{username}` is already taken."));
        return Ok(1);
    }

    if User::query().filter(User::email.eq(&email)).exists().await? {
        console.error(format!("Email `{email}` is already registered."));
        return Ok(1);
    }

    let password = match password {
        Some(pw) => pw,
        None => {
            console
                .password("Password (minimum 8 characters)")
                .required(true)
                .await?
        }
    };

    if password.len() < 8 {
        console.error("Password must be at least 8 characters.");
        return Ok(1);
    }

    create!(User {
        name: name.trim(),
        username: &username,
        email: &email,
        public_profile: !private,
        password: password.as_str(),
    })
    .await?;

    console.success(format!("Created user @{username} ({email})."));

    Ok(0)
}
