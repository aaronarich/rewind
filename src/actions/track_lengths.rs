use std::collections::HashMap;

use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::{cache, db};

use crate::actions::artwork::{
    BackfillOptions, LOCK_NAME, MAX_CONSECUTIVE_FAILURES, PendingRelease, Release, group_spellings,
};
use crate::config::services::{CoverArt, Spotify};
use crate::models::{Listen, TrackLengthLookup};
use crate::services::track_lengths::{TrackLengthFinder, TrackLengths};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct LengthsOutcome {
    pub lookups: usize,
    /// Releases where a source knew at least one of the tracks.
    pub found: usize,
    pub missing: usize,
    pub failed: usize,
    /// Releases with nothing on MusicBrainz, left unrecorded because Spotify was rate limited.
    pub skipped: usize,
    pub deferred: usize,
    pub listens_updated: u64,
    /// Lookups kept failing, so the run stopped early rather than keep hitting a struggling API.
    pub aborted: bool,
}

#[derive(Debug)]
pub enum LengthsLookup {
    Found {
        source: &'static str,
        matched: usize,
        wanted: usize,
    },
    Missing,
    Skipped,
    Failed(String),
}

#[derive(db::FromRow)]
struct KnownLength {
    user_id: i64,
    artist_name: String,
    track_name: String,
    duration_ms: i64,
}

#[derive(db::FromRow)]
struct TrackName {
    track_name: String,
}

/// Fill in how long tracks run for listens that arrived without a length, such as Last.fm imports.
///
/// Returns `None` without doing anything when a backfill is already running.
pub async fn backfill_track_lengths(
    config: &CoverArt,
    spotify: &Spotify,
    options: BackfillOptions,
    mut on_lookup: impl FnMut(&Release, &LengthsLookup, &LengthsOutcome),
) -> laravel::Result<Option<LengthsOutcome>> {
    let lock = cache::lock(LOCK_NAME, 30.minutes())?;

    lock.get(async || {
        let mut outcome = LengthsOutcome {
            listens_updated: copy_known_lengths().await?,
            ..Default::default()
        };
        let lookups = releases_to_look_up(options, &mut outcome).await?;
        let mut finder = TrackLengthFinder::new(config, spotify);
        let mut consecutive_failures = 0;

        for pending in lookups {
            let release = &pending.spellings[0];
            let tracks = tracks_without_length(&pending).await?;

            let lookup = match finder.find(&release.artist_name, &release.release_name, &tracks).await {
                Ok(lengths) => {
                    outcome.listens_updated += apply(&pending, &lengths).await?;
                    // Without Spotify's answer the release stays unrecorded, so a later run asks again.
                    if !lengths.spotify_skipped {
                        remember(&pending, lengths.source).await?;
                    }

                    match lengths.source {
                        Some(source) => {
                            outcome.found += 1;
                            LengthsLookup::Found {
                                source,
                                matched: lengths.durations_ms.len(),
                                wanted: tracks.len(),
                            }
                        }
                        None if lengths.spotify_skipped => {
                            outcome.skipped += 1;
                            LengthsLookup::Skipped
                        }
                        None => {
                            outcome.missing += 1;
                            LengthsLookup::Missing
                        }
                    }
                }
                Err(error) => {
                    outcome.failed += 1;
                    LengthsLookup::Failed(error.to_string())
                }
            };

            on_lookup(release, &lookup, &outcome);

            consecutive_failures = if matches!(lookup, LengthsLookup::Failed(_)) {
                consecutive_failures + 1
            } else {
                0
            };
            if consecutive_failures >= MAX_CONSECUTIVE_FAILURES {
                outcome.aborted = true;
                break;
            }

            lock.refresh().await?;
        }

        // The same track often sits on other releases too, or on listens with no release at all.
        outcome.listens_updated += copy_known_lengths().await?;

        Ok(outcome)
    })
    .await
}

/// Give a listen without a length the length of another listen to the same track, without asking anyone.
async fn copy_known_lengths() -> laravel::Result<u64> {
    let known = db::query!(
        "SELECT known.user_id, known.artist_name, known.track_name, MAX(known.duration_ms) AS duration_ms
         FROM listens AS known
         WHERE known.duration_ms IS NOT NULL
           AND EXISTS (
               SELECT 1 FROM listens AS other
               WHERE other.user_id = known.user_id
                 AND other.artist_name = known.artist_name
                 AND other.track_name = known.track_name
                 AND other.duration_ms IS NULL
           )
         GROUP BY known.user_id, known.artist_name, known.track_name"
    )
    .select_as::<KnownLength>()
    .await?;

    let mut updated = 0;

    for length in known {
        updated += update!(Listen::query().filter(
            Listen::user_id.eq(length.user_id)
                & Listen::artist_name.eq(&length.artist_name)
                & Listen::track_name.eq(&length.track_name)
                & Listen::duration_ms.is_null()
        ) {
            duration_ms: Some(length.duration_ms),
        })
        .await?;
    }

    Ok(updated)
}

/// The most played releases first, leaving out those looked up recently.
async fn releases_to_look_up(
    options: BackfillOptions,
    outcome: &mut LengthsOutcome,
) -> laravel::Result<Vec<PendingRelease>> {
    let releases = db::query!(
        "SELECT artist_name, release_name, COUNT(*) AS plays
         FROM listens
         WHERE duration_ms IS NULL AND release_name IS NOT NULL AND TRIM(release_name) != ''
         GROUP BY artist_name, release_name
         ORDER BY plays DESC, artist_name, release_name"
    )
    .select_as::<Release>()
    .await?;

    let checked: HashMap<String, TrackLengthLookup> = TrackLengthLookup::all()
        .await?
        .into_iter()
        .map(|lookup| (lookup.release_key.clone(), lookup))
        .collect();

    let mut lookups: Vec<PendingRelease> = group_spellings(releases)
        .into_iter()
        .filter(|pending| {
            checked
                .get(&pending.key)
                .is_none_or(|lookup| options.retry_missing || lookup.is_due_for_recheck())
        })
        .collect();

    if let Some(limit) = options.limit
        && lookups.len() > limit
    {
        outcome.deferred = lookups.len() - limit;
        lookups.truncate(limit);
    }
    outcome.lookups = lookups.len();

    Ok(lookups)
}

async fn tracks_without_length(pending: &PendingRelease) -> laravel::Result<Vec<String>> {
    let mut tracks: Vec<String> = Vec::new();

    for release in &pending.spellings {
        let (artist_name, release_name) = (&release.artist_name, &release.release_name);
        let names = db::query!(
            "SELECT DISTINCT track_name
             FROM listens
             WHERE artist_name = {artist_name} AND release_name = {release_name} AND duration_ms IS NULL"
        )
        .select_as::<TrackName>()
        .await?;

        for name in names {
            if !tracks.contains(&name.track_name) {
                tracks.push(name.track_name);
            }
        }
    }

    Ok(tracks)
}

async fn apply(pending: &PendingRelease, lengths: &TrackLengths) -> laravel::Result<u64> {
    let mut updated = 0;

    for release in &pending.spellings {
        for (track_name, duration_ms) in &lengths.durations_ms {
            updated += update!(Listen::query().filter(
                Listen::artist_name.eq(&release.artist_name)
                    & Listen::release_name.eq(&release.release_name)
                    & Listen::track_name.eq(track_name)
                    & Listen::duration_ms.is_null()
            ) {
                duration_ms: Some(*duration_ms),
            })
            .await?;
        }
    }

    Ok(updated)
}

async fn remember(pending: &PendingRelease, source: Option<&'static str>) -> laravel::Result<TrackLengthLookup> {
    let release = &pending.spellings[0];

    TrackLengthLookup::update_or_create(
        TrackLengthLookup::release_key.eq(&pending.key),
        create!(TrackLengthLookup {
            artist_name: release.artist_name.as_str(),
            release_name: release.release_name.as_str(),
            source,
            checked_at: laravel::now(),
            ..
        }),
    )
    .await
}
