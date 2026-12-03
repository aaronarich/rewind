use laravel::queue::{Queueable, job};

use crate::actions::artwork::{BackfillOptions, backfill};
use crate::actions::track_lengths::backfill_track_lengths;
use crate::config::services::{CoverArt, Spotify};

// Keeps a nightly run to a few minutes so it never holds up the queue's other jobs for long...
const NIGHTLY_LOOKUP_LIMIT: usize = 200;

#[derive(Queueable)]
pub struct BackfillArtwork;

#[job(timeout = 30.minutes())]
impl BackfillArtwork {
    pub async fn handle(self) -> laravel::Result<()> {
        let config = laravel::config().section::<CoverArt>().clone();
        let spotify = laravel::config().section::<Spotify>().clone();
        let options = BackfillOptions {
            limit: Some(NIGHTLY_LOOKUP_LIMIT),
            retry_missing: false,
        };

        let Some(outcome) = backfill(&config, &spotify, options, |_, _, _| {}).await? else {
            return Ok(());
        };

        tracing::info!(
            found = outcome.found,
            missing = outcome.missing,
            failed = outcome.failed,
            skipped = outcome.skipped,
            linked = outcome.linked,
            deferred = outcome.deferred,
            listens_updated = outcome.listens_updated,
            "artwork backfill finished"
        );

        if outcome.aborted {
            return Err(laravel::Error::msg(
                "artwork backfill stopped early after repeated lookup failures",
            ));
        }

        Ok(())
    }
}

#[derive(Queueable)]
pub struct BackfillTrackLengths;

#[job(timeout = 30.minutes())]
impl BackfillTrackLengths {
    pub async fn handle(self) -> laravel::Result<()> {
        let config = laravel::config().section::<CoverArt>().clone();
        let spotify = laravel::config().section::<Spotify>().clone();
        let options = BackfillOptions {
            limit: Some(NIGHTLY_LOOKUP_LIMIT),
            retry_missing: false,
        };

        let Some(outcome) = backfill_track_lengths(&config, &spotify, options, |_, _, _| {}).await? else {
            return Ok(());
        };

        tracing::info!(
            found = outcome.found,
            missing = outcome.missing,
            failed = outcome.failed,
            skipped = outcome.skipped,
            deferred = outcome.deferred,
            listens_updated = outcome.listens_updated,
            "track length backfill finished"
        );

        if outcome.aborted {
            return Err(laravel::Error::msg(
                "track length backfill stopped early after repeated lookup failures",
            ));
        }

        Ok(())
    }
}
