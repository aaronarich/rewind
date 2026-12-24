use laravel::model::model;
use laravel::time::Timestamp;

/// One copy of a user's library on one service, held until it is transferred or discarded.
#[model]
pub struct LibrarySnapshot {
    pub id: i64,
    pub user_id: i64,
    pub status: String,
    pub error: Option<String>,
    pub completed_at: Option<Timestamp>,
    /// Which service the copy was read from.
    #[default]
    pub source: String,
    /// How far an upload to Spotify has got. Apple Music copies only.
    pub transfer_status: Option<String>,
    pub transfer_note: Option<String>,
    pub transfer_resumes_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl LibrarySnapshot {
    pub const RUNNING: &str = "running";
    pub const COMPLETE: &str = "complete";
    pub const FAILED: &str = "failed";

    pub const SPOTIFY: &str = "spotify";
    pub const APPLE_MUSIC: &str = "apple_music";
    /// An Apple Music upload still arriving. It takes over from the last one only once it is whole.
    pub const APPLE_UPLOAD: &str = "apple_upload";

    pub const MATCHING: &str = "matching";
    pub const MATCHED: &str = "matched";
    pub const ADDING: &str = "adding";
    pub const ADDED: &str = "added";
}

#[model]
pub struct SnapshotPlaylist {
    pub id: i64,
    pub library_snapshot_id: i64,
    pub external_id: String,
    pub name: String,
    pub description: Option<String>,
    pub readable: bool,
    pub reported_total: i64,
    /// The playlist made for this one on the destination service.
    pub target_id: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A saved song, saved album, followed artist or playlist entry, told apart by `kind`.
#[model]
pub struct SnapshotItem {
    pub id: i64,
    pub library_snapshot_id: i64,
    pub snapshot_playlist_id: Option<i64>,
    pub kind: String,
    pub position: i64,
    pub external_id: Option<String>,
    pub isrc: Option<String>,
    pub name: String,
    pub artist_name: Option<String>,
    pub album_name: Option<String>,
    pub added_at: Option<String>,
    /// The destination's ID, empty when looked for and not found.
    pub match_id: Option<String>,
    #[default]
    pub added: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl SnapshotItem {
    pub const SAVED_TRACK: &str = "saved_track";
    pub const SAVED_ALBUM: &str = "saved_album";
    pub const FOLLOWED_ARTIST: &str = "followed_artist";
    pub const PLAYLIST_TRACK: &str = "playlist_track";
}
