use std::collections::HashMap;

use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::{cache, db, storage};

use crate::config::services::{CoverArt, Spotify};
use crate::models::{Artwork, Listen};
use crate::services::cover_art::{CoverArtFinder, CoverImage};

// Shared with the track length backfill: both search MusicBrainz, which allows one request a second in total.
pub(crate) const LOCK_NAME: &str = "artwork-backfill";
pub(crate) const MAX_CONSECUTIVE_FAILURES: usize = 5;

#[derive(Debug, Default, Clone, Copy)]
pub struct BackfillOptions {
    /// Look up at most this many releases, leaving the rest for a later run.
    pub limit: Option<usize>,
    /// Look up releases again even when a recent lookup found nothing.
    pub retry_missing: bool,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BackfillOutcome {
    pub lookups: usize,
    pub found: usize,
    pub missing: usize,
    pub failed: usize,
    /// Releases whose new listens were pointed at artwork cached by an earlier run.
    pub linked: usize,
    pub deferred: usize,
    pub listens_updated: u64,
    /// Lookups kept failing, so the run stopped early rather than keep hitting a struggling API.
    pub aborted: bool,
}

#[derive(Debug, Clone, db::FromRow)]
pub struct Release {
    pub artist_name: String,
    pub release_name: String,
    pub plays: i64,
}

#[derive(Debug)]
pub enum Lookup {
    Found { source: &'static str },
    Missing,
    Failed(String),
}

/// Every spelling of one release found in `listens`, most played first.
pub(crate) struct PendingRelease {
    pub(crate) key: String,
    pub(crate) spellings: Vec<Release>,
}

/// Cache cover art for releases whose listens have none, then point those listens at it.
///
/// Returns `None` without doing anything when another backfill is already running.
pub async fn backfill(
    config: &CoverArt,
    spotify: &Spotify,
    options: BackfillOptions,
    mut on_lookup: impl FnMut(&Release, &Lookup, &BackfillOutcome),
) -> laravel::Result<Option<BackfillOutcome>> {
    // Refreshed after every lookup, so this only has to outlast the slowest one with all its retries...
    let lock = cache::lock(LOCK_NAME, 30.minutes())?;

    lock.get(async || {
        let mut outcome = BackfillOutcome::default();
        let lookups = link_cached_artwork(options, &mut outcome).await?;
        let mut finder = CoverArtFinder::new(config, spotify);
        let mut consecutive_failures = 0;

        for pending in lookups {
            let release = &pending.spellings[0];
            let lookup = match finder.find(&release.artist_name, &release.release_name).await {
                Ok(Some(image)) => {
                    let artwork = remember(&pending, Some(&image)).await?;
                    outcome.found += 1;
                    outcome.listens_updated += link(&pending, &artwork).await?;
                    Lookup::Found { source: image.source }
                }
                Ok(None) => {
                    remember(&pending, None).await?;
                    outcome.missing += 1;
                    Lookup::Missing
                }
                Err(error) => {
                    outcome.failed += 1;
                    Lookup::Failed(error.to_string())
                }
            };

            on_lookup(release, &lookup, &outcome);

            consecutive_failures = if matches!(lookup, Lookup::Failed(_)) {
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

        Ok(outcome)
    })
    .await
}

/// Link releases that already have cached artwork and return the ones that need a lookup.
async fn link_cached_artwork(
    options: BackfillOptions,
    outcome: &mut BackfillOutcome,
) -> laravel::Result<Vec<PendingRelease>> {
    let known: HashMap<String, Artwork> = Artwork::all()
        .await?
        .into_iter()
        .map(|artwork| (artwork.release_key.clone(), artwork))
        .collect();

    let mut lookups = Vec::new();

    for pending in releases_without_artwork().await? {
        match known.get(&pending.key) {
            Some(artwork) if artwork.path.is_some() => {
                outcome.linked += 1;
                outcome.listens_updated += link(&pending, artwork).await?;
            }
            Some(artwork) if !options.retry_missing && !artwork.is_due_for_recheck() => {}
            _ => lookups.push(pending),
        }
    }

    if let Some(limit) = options.limit
        && lookups.len() > limit
    {
        outcome.deferred = lookups.len() - limit;
        lookups.truncate(limit);
    }
    outcome.lookups = lookups.len();

    Ok(lookups)
}

/// Group the most played releases first so a limited run covers the artwork seen most often.
async fn releases_without_artwork() -> laravel::Result<Vec<PendingRelease>> {
    let releases = db::query!(
        "SELECT artist_name, release_name, COUNT(*) AS plays
         FROM listens
         WHERE artwork_url IS NULL AND release_name IS NOT NULL AND TRIM(release_name) != ''
         GROUP BY artist_name, release_name
         ORDER BY plays DESC, artist_name, release_name"
    )
    .select_as::<Release>()
    .await?;

    Ok(group_spellings(releases))
}

/// Collect differently-cased spellings of one release, keeping the order of each release's first appearance.
pub(crate) fn group_spellings(releases: Vec<Release>) -> Vec<PendingRelease> {
    let mut pending: Vec<PendingRelease> = Vec::new();
    let mut positions: HashMap<String, usize> = HashMap::new();

    for release in releases {
        let key = Artwork::key_for(&release.artist_name, &release.release_name);

        match positions.get(&key) {
            Some(&position) => pending[position].spellings.push(release),
            None => {
                positions.insert(key.clone(), pending.len());
                pending.push(PendingRelease {
                    key,
                    spellings: vec![release],
                });
            }
        }
    }

    pending
}

async fn remember(pending: &PendingRelease, image: Option<&CoverImage>) -> laravel::Result<Artwork> {
    let path = match image {
        Some(image) => {
            let path = format!("artwork/{}/{}.{}", &pending.key[..2], pending.key, image.extension);
            storage::disk("public")?.put(&path, image.bytes.as_slice()).await?;
            Some(path)
        }
        None => None,
    };
    let release = &pending.spellings[0];

    Artwork::update_or_create(
        Artwork::release_key.eq(&pending.key),
        create!(Artwork {
            artist_name: release.artist_name.as_str(),
            release_name: release.release_name.as_str(),
            path,
            source: image.map(|image| image.source),
            checked_at: laravel::now(),
            ..
        }),
    )
    .await
}

async fn link(pending: &PendingRelease, artwork: &Artwork) -> laravel::Result<u64> {
    let Some(path) = artwork.path.as_deref() else {
        return Ok(0);
    };
    let url = storage::disk("public")?.url(path).await?;
    let mut updated = 0;

    for release in &pending.spellings {
        updated += update!(Listen::query().filter(
            Listen::artist_name.eq(&release.artist_name)
                & Listen::release_name.eq(&release.release_name)
                & Listen::artwork_url.is_null()
        ) {
            artwork_url: Some(url.as_str()),
        })
        .await?;
    }

    Ok(updated)
}
