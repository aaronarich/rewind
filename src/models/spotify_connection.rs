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
    #[default]
    pub needs_reauth: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}
