use laravel::model::{BelongsTo, create, model};
use laravel::time::{Dates, Timestamp, ToSpan};

use crate::models::User;

#[model(table = "now_playing")]
pub struct NowPlaying {
    pub id: i64,
    pub user_id: i64,
    pub artist_name: String,
    pub track_name: String,
    pub release_name: Option<String>,
    pub duration_ms: Option<i64>,
    pub source: String,
    pub artwork_url: Option<String>,
    pub started_at: Timestamp,
    pub expires_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

pub struct NowPlayingTrack {
    pub artist_name: String,
    pub track_name: String,
    pub release_name: Option<String>,
    pub duration_ms: Option<i64>,
    pub source: String,
    pub artwork_url: Option<String>,
}

impl NowPlaying {
    pub fn is_active(&self) -> bool {
        self.expires_at > laravel::now().timestamp()
    }

    pub async fn active_for(user_id: i64) -> laravel::Result<Option<Self>> {
        let now = laravel::now().timestamp();

        Self::query()
            .filter(Self::user_id.eq(user_id) & Self::expires_at.gt(now))
            .first()
            .await
    }

    pub async fn set_for(user_id: i64, track: NowPlayingTrack) -> laravel::Result<Self> {
        let ttl_seconds = track
            .duration_ms
            .filter(|ms| *ms > 0)
            .map(|ms| (ms / 1000).clamp(30, 1800))
            .unwrap_or(300);

        Self::set_for_with_ttl(user_id, track, ttl_seconds).await
    }

    pub async fn set_for_with_ttl(user_id: i64, track: NowPlayingTrack, ttl_seconds: i64) -> laravel::Result<Self> {
        let started_at = laravel::now().timestamp();
        let expires_at = started_at.plus(ttl_seconds.clamp(15, 1800).seconds());

        Self::set_between(user_id, track, started_at, expires_at).await
    }

    pub async fn set_between(
        user_id: i64,
        track: NowPlayingTrack,
        started_at: Timestamp,
        expires_at: Timestamp,
    ) -> laravel::Result<Self> {
        Self::update_or_create(
            Self::user_id.eq(user_id),
            create!(Self {
                artist_name: track.artist_name,
                track_name: track.track_name,
                release_name: track.release_name,
                duration_ms: track.duration_ms,
                source: track.source,
                artwork_url: track.artwork_url,
                started_at,
                expires_at,
                ..
            }),
        )
        .await
    }

    /// The user's row whether or not it has expired, for telling a new track from the one already stored.
    pub async fn latest_for(user_id: i64) -> laravel::Result<Option<Self>> {
        Self::query().filter(Self::user_id.eq(user_id)).first().await
    }

    pub fn is_track(&self, track: &NowPlayingTrack) -> bool {
        self.source == track.source
            && self.artist_name == track.artist_name
            && self.track_name == track.track_name
            && self.release_name == track.release_name
    }

    pub async fn clear_for_source(user_id: i64, source: &str) -> laravel::Result<()> {
        Self::query()
            .filter(Self::user_id.eq(user_id) & Self::source.eq(source))
            .delete()
            .await?;

        Ok(())
    }
}
