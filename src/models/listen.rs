use laravel::auth::policy;
use laravel::model::{BelongsTo, Faker, FoundOrCreated, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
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
    pub async fn record(input: NewListen) -> laravel::Result<FoundOrCreated<Self>> {
        Self::first_or_create(
            Self::user_id.eq(input.user_id)
                & Self::played_at.eq(input.played_at)
                & Self::track_name.eq(&input.track_name),
            create!(Self {
                artist_name: input.artist_name,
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
