use laravel::auth::policy;
use laravel::db;
use laravel::model::{BelongsTo, Faker, FoundOrCreated, IntoCreate, create, factory, model};
use laravel::time::{Dates, Timestamp, ToSpan};
use serde_json::Value;

use crate::models::User;

#[model]
pub struct Listen {
    pub id: i64,
    pub user_id: i64,
    pub artist_name: String,
    pub track_name: String,
    pub release_name: Option<String>,
    pub duration_ms: Option<i64>,
    pub isrc: Option<String>,
    pub external_id: Option<String>,
    pub source: String,
    pub played_at: Timestamp,
    pub artwork_url: Option<String>,
    #[serde(skip)]
    pub raw_payload: Option<Value>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

pub struct NewListen {
    pub user_id: i64,
    pub artist_name: String,
    pub track_name: String,
    pub release_name: Option<String>,
    pub duration_ms: Option<i64>,
    pub isrc: Option<String>,
    pub external_id: Option<String>,
    pub source: String,
    pub played_at: Timestamp,
    pub artwork_url: Option<String>,
    pub raw_payload: Option<Value>,
}

impl Listen {
    /// Record a listen, deduplicating exact matches and cross-source plays within a track-length window.
    pub async fn record(input: NewListen) -> laravel::Result<FoundOrCreated<Self>> {
        if let Some(existing) = Self::find_near_duplicate(&input).await? {
            return Ok(FoundOrCreated::Found(existing));
        }

        Self::first_or_create(
            Self::user_id.eq(input.user_id)
                & Self::played_at.eq(input.played_at)
                & Self::artist_name.eq(&input.artist_name)
                & Self::track_name.eq(&input.track_name),
            create!(Self {
                release_name: input.release_name,
                duration_ms: input.duration_ms,
                isrc: input.isrc,
                external_id: input.external_id,
                source: input.source,
                artwork_url: input.artwork_url,
                raw_payload: input.raw_payload,
                ..
            }),
        )
        .found_or_created()
        .await
    }

    async fn find_near_duplicate(input: &NewListen) -> laravel::Result<Option<Self>> {
        let window_secs = input
            .duration_ms
            .filter(|ms| *ms > 0)
            .map(|ms| (ms / 1000).clamp(60, 300))
            .unwrap_or(180);

        let low = input.played_at.minus(window_secs.seconds());
        let high = input.played_at.plus(window_secs.seconds());
        let user_id = input.user_id;

        if let Some(isrc) = input.isrc.as_deref().filter(|v| !v.is_empty()) {
            let match_id = db::query!(
                "SELECT id FROM listens
                 WHERE user_id = {user_id}
                   AND isrc = {isrc}
                   AND played_at >= {low}
                   AND played_at <= {high}
                 LIMIT 1"
            )
            .scalar::<i64>()
            .await?;

            if let Some(id) = match_id {
                return Self::find(id).await;
            }
        }

        let artist_lower = input.artist_name.to_lowercase();
        let track_lower = input.track_name.to_lowercase();

        let match_id = db::query!(
            "SELECT id FROM listens
             WHERE user_id = {user_id}
               AND LOWER(artist_name) = {artist_lower}
               AND LOWER(track_name) = {track_lower}
               AND played_at >= {low}
               AND played_at <= {high}
             LIMIT 1"
        )
        .scalar::<i64>()
        .await?;

        match match_id {
            Some(id) => Self::find(id).await,
            None => Ok(None),
        }
    }
}

pub struct ListenPolicy;

#[policy]
impl ListenPolicy {
    pub fn delete(user: &User, listen: &Listen) -> bool {
        user.id == listen.user_id
    }
}

#[factory(Listen)]
pub struct ListenFactory;

impl ListenFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Listen> {
        create!(Listen {
            user: User::factory(),
            artist_name: fake.name(),
            track_name: fake.sentence(),
            release_name: Some(fake.sentence()),
            duration_ms: Some(210_000),
            source: "listenbrainz",
            played_at: laravel::now(),
        })
    }
}
