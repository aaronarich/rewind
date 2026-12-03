use std::collections::HashMap;
use std::time::Duration;

use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::{cache, db, storage};

use crate::config::services::{CoverArt, Spotify};
use crate::models::{Artwork, Listen};
use crate::services::cover_art::{CoverArtFinder, CoverImage, LookupError, download_spotify_image};
use crate::services::spotify::{SPOTIFY_CDN_HOST, SpotifyError};

// Shared with the track length backfill: both search MusicBrainz, which allows one request a second in total.
pub(crate) const LOCK_NAME: &str = "artwork-backfill";
pub(crate) const MAX_CONSECUTIVE_FAILURES: usize = 5;
const LIVE_MIRROR_TIMEOUT: Duration = Duration::from_secs(5);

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
    /// Releases only Spotify could still have had, left unrecorded because it was rate limited.
    pub skipped: usize,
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
    Skipped,
    Failed(String),
}

/// Every spelling of one release found in `listens`, most played first.
pub(crate) struct PendingRelease {
    pub(crate) key: String,
    pub(crate) spellings: Vec<Release>,
}

#[derive(db::FromRow)]
struct ArtworkReleaseRow {
    artist_name: String,
    release_name: String,
    plays: i64,
    mirror_url: Option<String>,
    mirror_created_at: Option<laravel::time::Timestamp>,
}

struct PendingArtwork {
    release: PendingRelease,
    mirror_url: Option<String>,
    mirror_created_at: Option<laravel::time::Timestamp>,
}

/// Mirror a Spotify cover URL onto local public storage, reusing cached artwork when the release is already stored.
///
/// Falls back to `external_url` on any download or storage error so live scrobbling never fails over artwork.
pub async fn mirror_spotify_artwork(
    artist_name: &str,
    release_name: Option<&str>,
    external_url: Option<&str>,
) -> Option<String> {
    let Some(release) = release_name.map(str::trim).filter(|name| !name.is_empty()) else {
        return external_url.map(ToOwned::to_owned);
    };

    let key = Artwork::key_for(artist_name, release);

    match Artwork::first_where(Artwork::release_key.eq(&key)).await {
        Ok(Some(artwork)) if artwork.path.is_some() => {
            if let Some(url) = cached_url(&artwork).await {
                return Some(url);
            }
        }
        Ok(_) => {}
        Err(error) => {
            tracing::warn!(artist = artist_name, release, error = %error, "failed checking cached artwork");
        }
    }

    let url = external_url?;
    let user_agent = laravel::config().section::<CoverArt>().user_agent();

    let image = match download_spotify_image(url, &user_agent, 1, Some(LIVE_MIRROR_TIMEOUT)).await {
        Ok(Some(image)) => image,
        Ok(None) => return Some(url.to_owned()),
        Err(error) => {
            tracing::warn!(artist = artist_name, release, url, error = %error, "failed mirroring Spotify artwork");
            return Some(url.to_owned());
        }
    };

    match remember_release(&key, artist_name, release, Some(&image)).await {
        Ok(artwork) => cached_url(&artwork).await.or_else(|| Some(url.to_owned())),
        Err(error) => {
            tracing::warn!(artist = artist_name, release, error = %error, "failed saving mirrored Spotify artwork");
            Some(url.to_owned())
        }
    }
}

/// Cache cover art for releases whose listens have none (or still point at Spotify's CDN), then point those listens at it.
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
        let user_agent = config.user_agent();
        let mut consecutive_failures = 0;

        for pending in lookups {
            let release = &pending.release.spellings[0];
            let found = match pending.mirror_url.as_deref() {
                Some(url) => match download_spotify_image(url, &user_agent, 3, None).await {
                    Ok(Some(image)) => Ok(Some(image)),
                    Ok(None) => finder.find(&release.artist_name, &release.release_name).await,
                    Err(error) => Err(error.into()),
                },
                None => finder.find(&release.artist_name, &release.release_name).await,
            };

            let lookup = match found {
                Ok(Some(image)) => {
                    let artwork = remember(&pending.release, Some(&image)).await?;
                    outcome.found += 1;
                    outcome.listens_updated += link(&pending.release, &artwork).await?;
                    Lookup::Found { source: image.source }
                }
                Ok(None) => {
                    remember(&pending.release, None).await?;
                    outcome.missing += 1;
                    Lookup::Missing
                }
                Err(LookupError::Spotify(SpotifyError::RateLimited { .. })) => {
                    outcome.skipped += 1;
                    Lookup::Skipped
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

/// Link releases that already have cached artwork and return the ones that need a lookup or mirror.
async fn link_cached_artwork(
    options: BackfillOptions,
    outcome: &mut BackfillOutcome,
) -> laravel::Result<Vec<PendingArtwork>> {
    let known: HashMap<String, Artwork> = Artwork::all()
        .await?
        .into_iter()
        .map(|artwork| (artwork.release_key.clone(), artwork))
        .collect();

    let mut lookups = Vec::new();

    for pending in releases_needing_artwork().await? {
        match known.get(&pending.release.key) {
            Some(artwork) if artwork.path.is_some() => {
                outcome.linked += 1;
                outcome.listens_updated += link(&pending.release, artwork).await?;
            }
            Some(artwork)
                if !options.retry_missing
                    && !artwork.is_due_for_recheck()
                    && !pending
                        .mirror_created_at
                        .is_some_and(|created_at| created_at > artwork.checked_at) => {}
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
async fn releases_needing_artwork() -> laravel::Result<Vec<PendingArtwork>> {
    let spotify_pattern = format!("{SPOTIFY_CDN_HOST}%");
    let rows = db::query!(
        "SELECT artist_name, release_name, COUNT(*) AS plays,
                MAX(CASE WHEN artwork_url LIKE {spotify_pattern} THEN artwork_url END) AS mirror_url,
                MAX(CASE WHEN artwork_url LIKE {spotify_pattern} THEN created_at END) AS mirror_created_at
         FROM listens
         WHERE (artwork_url IS NULL OR artwork_url LIKE {spotify_pattern})
           AND release_name IS NOT NULL AND TRIM(release_name) != ''
         GROUP BY artist_name, release_name
         ORDER BY plays DESC, artist_name, release_name"
    )
    .select_as::<ArtworkReleaseRow>()
    .await?;

    let mut pending: Vec<PendingArtwork> = Vec::new();
    let mut positions: HashMap<String, usize> = HashMap::new();

    for row in rows {
        let key = Artwork::key_for(&row.artist_name, &row.release_name);
        let release = Release {
            artist_name: row.artist_name,
            release_name: row.release_name,
            plays: row.plays,
        };

        match positions.get(&key) {
            Some(&position) => {
                if pending[position].mirror_url.is_none() {
                    pending[position].mirror_url = row.mirror_url;
                }
                if let Some(created_at) = row.mirror_created_at {
                    pending[position].mirror_created_at = Some(
                        pending[position]
                            .mirror_created_at
                            .map_or(created_at, |prev| prev.max(created_at)),
                    );
                }
                pending[position].release.spellings.push(release);
            }
            None => {
                positions.insert(key.clone(), pending.len());
                pending.push(PendingArtwork {
                    release: PendingRelease {
                        key,
                        spellings: vec![release],
                    },
                    mirror_url: row.mirror_url,
                    mirror_created_at: row.mirror_created_at,
                });
            }
        }
    }

    Ok(pending)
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

async fn cached_url(artwork: &Artwork) -> Option<String> {
    let path = artwork.path.as_deref()?;
    let disk = storage::disk("public").ok()?;

    disk.url(path).await.ok()
}

async fn remember(pending: &PendingRelease, image: Option<&CoverImage>) -> laravel::Result<Artwork> {
    let release = &pending.spellings[0];

    remember_release(&pending.key, &release.artist_name, &release.release_name, image).await
}

async fn remember_release(
    key: &str,
    artist_name: &str,
    release_name: &str,
    image: Option<&CoverImage>,
) -> laravel::Result<Artwork> {
    let path = match image {
        Some(image) => {
            let path = format!("artwork/{}/{key}.{}", &key[..2], image.extension);
            storage::disk("public")?.put(&path, image.bytes.as_slice()).await?;
            Some(path)
        }
        None => None,
    };

    Artwork::update_or_create(
        Artwork::release_key.eq(key),
        create!(Artwork {
            artist_name,
            release_name,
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
                & (Listen::artwork_url.is_null() | Listen::artwork_url.starts_with(SPOTIFY_CDN_HOST))
        ) {
            artwork_url: Some(url.as_str()),
        })
        .await?;
    }

    Ok(updated)
}
