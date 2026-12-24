use laravel::crypt::Encrypted;
use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::User;

#[model]
pub struct SpotifyConnection {
    pub id: i64,
    pub user_id: i64,
    pub spotify_user_id: Option<String>,
    pub display_name: Option<String>,
    #[serde(skip)]
    pub access_token: Encrypted<String>,
    #[serde(skip)]
    pub refresh_token: Encrypted<String>,
    pub expires_at: Timestamp,
    pub last_cursor_ms: Option<i64>,
    pub last_synced_at: Option<Timestamp>,
    pub last_error: Option<String>,
    pub scopes: Option<String>,
    #[default]
    pub needs_reauth: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl SpotifyConnection {
    pub fn has_scope(&self, scope: &str) -> bool {
        self.scopes
            .as_deref()
            .is_some_and(|scopes| scopes.split_whitespace().any(|s| s == scope))
    }

    pub fn has_library_scopes(&self) -> bool {
        self.has_scope("user-library-read") && self.has_scope("user-follow-read")
    }

    /// Whether an uploaded library can be saved to this account.
    pub fn has_library_write_scopes(&self) -> bool {
        self.has_scope("user-library-modify") && self.has_scope("user-follow-modify") && self.has_playlist_scopes()
    }

    pub fn has_playlist_scopes(&self) -> bool {
        self.has_scope("playlist-modify-private") && self.has_scope("playlist-modify-public")
    }
}
