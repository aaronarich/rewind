use laravel::auth::policy;
use laravel::db;
use laravel::model::{BelongsTo, Faker, FoundOrCreated, IntoCreate, create, factory, model};
use laravel::time::{Dates, Timestamp, ToSpan};
use serde_json::Value;

use crate::models::User;

const CROSS_SOURCE_SLACK_SECS: i64 = 60;
const DEFAULT_DURATION_SECS: i64 = 180;
const MIN_CROSS_SOURCE_WINDOW_SECS: i64 = 60;
const MAX_CROSS_SOURCE_WINDOW_SECS: i64 = 3_600;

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

#[derive(Clone, Debug)]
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

#[derive(db::FromRow)]
struct DuplicateCandidate {
    id: i64,
    artist_name: String,
    track_name: String,
    duration_ms: Option<i64>,
    isrc: Option<String>,
    external_id: Option<String>,
    played_at: Timestamp,
}

impl Listen {
    /// Record a listen, deduplicating exact matches and cross-source plays across start/stop timestamp differences.
    pub async fn record(input: NewListen) -> laravel::Result<FoundOrCreated<Self>> {
        if let Some(existing) = Self::find_cross_source_duplicate(&input).await? {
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

    async fn find_cross_source_duplicate(input: &NewListen) -> laravel::Result<Option<Self>> {
        // Wide prefilter window so longer tracks (whose stored duration may exceed the incoming one) are fetched and checked accurately in Rust.
        let incoming_secs = input
            .duration_ms
            .filter(|ms| *ms > 0)
            .map(|ms| (ms + 999) / 1000)
            .unwrap_or(DEFAULT_DURATION_SECS);
        let prefilter_secs = (incoming_secs.max(900) + CROSS_SOURCE_SLACK_SECS).min(MAX_CROSS_SOURCE_WINDOW_SECS);

        let low = input.played_at.minus(prefilter_secs.seconds());
        let high = input.played_at.plus(prefilter_secs.seconds());
        let user_id = input.user_id;
        let source = &input.source;

        // Single indexed scan on (user_id, played_at) keeps cross-source matching Unicode-accurate in Rust
        // without relying on SQLite's ASCII-only LOWER().
        let candidates = db::query!(
            "SELECT id, artist_name, track_name, duration_ms, isrc, external_id, played_at
             FROM listens
             WHERE user_id = {user_id}
               AND source != {source}
               AND played_at > {low}
               AND played_at < {high}"
        )
        .select_as::<DuplicateCandidate>()
        .await?;

        let incoming_artist_lower = input.artist_name.to_lowercase();
        let incoming_track_lower = input.track_name.to_lowercase();

        for candidate in candidates {
            let id_match = input
                .isrc
                .as_deref()
                .filter(|v| !v.is_empty())
                .is_some_and(|v| candidate.isrc.as_deref() == Some(v))
                || input
                    .external_id
                    .as_deref()
                    .filter(|v| !v.is_empty())
                    .is_some_and(|v| candidate.external_id.as_deref() == Some(v));

            let name_match = candidate.artist_name.to_lowercase() == incoming_artist_lower
                && candidate.track_name.to_lowercase() == incoming_track_lower;

            if !id_match && !name_match {
                continue;
            }

            let effective_duration_secs = input
                .duration_ms
                .into_iter()
                .chain(candidate.duration_ms)
                .filter(|ms| *ms > 0)
                .map(|ms| (ms + 999) / 1000)
                .max()
                .unwrap_or(DEFAULT_DURATION_SECS);

            let max_diff_secs = (effective_duration_secs + CROSS_SOURCE_SLACK_SECS)
                .clamp(MIN_CROSS_SOURCE_WINDOW_SECS, MAX_CROSS_SOURCE_WINDOW_SECS);
            let diff_secs = (input.played_at.as_second() - candidate.played_at.as_second()).abs();

            if diff_secs < max_diff_secs {
                return Self::find(candidate.id).await;
            }
        }

        Ok(None)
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
