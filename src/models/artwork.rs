use laravel::model::model;
use laravel::time::{Dates, Timestamp, ToSpan};
use sha2::{Digest, Sha256};

const RECHECK_MISSING_AFTER_DAYS: i64 = 30;

/// The cover art lookup for one release. A row without a `path` records that nothing was found.
#[model]
pub struct Artwork {
    pub id: i64,
    pub release_key: String,
    pub artist_name: String,
    pub release_name: String,
    pub path: Option<String>,
    pub source: Option<String>,
    pub checked_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Artwork {
    /// Identify a release case-insensitively so differently-cased scrobbles share one cached image.
    pub fn key_for(artist_name: &str, release_name: &str) -> String {
        let identity = format!(
            "{}\u{1f}{}",
            artist_name.trim().to_lowercase(),
            release_name.trim().to_lowercase()
        );

        hex::encode(Sha256::digest(identity))
    }

    pub fn is_due_for_recheck(&self) -> bool {
        self.path.is_none() && self.checked_at <= laravel::now().timestamp().minus(RECHECK_MISSING_AFTER_DAYS.days())
    }
}
