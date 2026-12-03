use laravel::model::model;
use laravel::time::{Dates, Timestamp, ToSpan};

const RECHECK_AFTER_DAYS: i64 = 30;

/// When a release's track lengths were last looked up. `source` is empty when no source knew any of its tracks.
///
/// Keyed like `Artwork` (`Artwork::key_for`), but kept apart from it: an artwork row without a path means "no
/// cover exists", which a lengths lookup must not imply.
#[model]
pub struct TrackLengthLookup {
    pub id: i64,
    pub release_key: String,
    pub artist_name: String,
    pub release_name: String,
    pub source: Option<String>,
    pub checked_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl TrackLengthLookup {
    /// Only releases that still have listens without a length are looked at again, so this is about how often.
    pub fn is_due_for_recheck(&self) -> bool {
        self.checked_at <= laravel::now().timestamp().minus(RECHECK_AFTER_DAYS.days())
    }
}
