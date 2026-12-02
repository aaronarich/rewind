use laravel::console::{Console, command};
use laravel::model::create;

use crate::models::User;

#[derive(Debug, thiserror::Error)]
pub enum CreateUserError {
    #[error("{0}")]
    Invalid(&'static str),
    #[error("Username `@{0}` is already taken.")]
    DuplicateUsername(String),
    #[error("Email `{0}` is already registered.")]
    DuplicateEmail(String),
    #[error("{0}")]
    Database(laravel::Error),
}

impl From<laravel::Error> for CreateUserError {
    fn from(error: laravel::Error) -> Self {
        Self::Database(error)
    }
}

pub async fn create_user_account(
    name: &str,
    username: &str,
    email: &str,
    password: &str,
    public_profile: bool,
) -> Result<User, CreateUserError> {
    let name = name.trim();
    let username = username.trim().to_lowercase();
    let email = email.trim().to_lowercase();

    if name.is_empty() || name.chars().count() > 255 {
        return Err(CreateUserError::Invalid(
            "Name is required and must be at most 255 characters.",
        ));
    }

    if username.len() < 2
        || username.len() > 32
        || !username
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return Err(CreateUserError::Invalid(
            "Username must be 2–32 characters using only letters, numbers, hyphens, or underscores.",
        ));
    }

    if !is_valid_email(&email) {
        return Err(CreateUserError::Invalid("Email must be a valid email address."));
    }

    if password.len() < 8 {
        return Err(CreateUserError::Invalid("Password must be at least 8 characters."));
    }

    if User::query().filter(User::username.eq(&username)).exists().await? {
        return Err(CreateUserError::DuplicateUsername(username));
    }

    if User::query().filter(User::email.eq(&email)).exists().await? {
        return Err(CreateUserError::DuplicateEmail(email));
    }

    let user = create!(User {
        name,
        username: &username,
        email: &email,
        public_profile,
        password,
    })
    .await?;

    Ok(user)
}

fn is_valid_email(email: &str) -> bool {
    if email.len() > 254 || email.chars().any(char::is_whitespace) {
        return false;
    }

    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };

    !local.is_empty()
        && !domain.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

/// Create a Rewind user account from the CLI (recommended when ALLOW_REGISTRATION=false).
#[command("rewind:create-user")]
pub async fn create_user(
    /// Display name for the account.
    name: String,
    /// Public username (lowercase letters, numbers, hyphens, underscores).
    username: String,
    /// Email address used to sign in.
    email: String,
    /// Password (prefer omitting this flag to enter it via the hidden prompt).
    #[arg(long)]
    password: Option<String>,
    /// Keep public website API endpoints disabled for this account.
    #[arg(long)]
    private: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let password = match password {
        Some(pw) => pw,
        None => {
            console
                .password("Password (minimum 8 characters)")
                .required(true)
                .await?
        }
    };

    match create_user_account(&name, &username, &email, &password, !private).await {
        Ok(user) => {
            console.success(format!("Created user @{} ({}).", user.username, user.email));
            Ok(0)
        }
        Err(CreateUserError::Database(error)) => Err(error),
        Err(error) => {
            console.error(error.to_string());
            Ok(1)
        }
    }
}
