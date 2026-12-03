mod backfill_artwork;
pub mod create_user;
pub mod import_lastfm;
pub mod import_spotify;
mod inspire;
mod set_avatar;
mod sync_spotify;

use laravel::schedule::{self, Schedule};

use crate::jobs::{BackfillArtwork, SyncAllSpotifyConnections};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule
        .job(SyncAllSpotifyConnections)
        .every_fifteen_minutes()
        .without_overlapping();

    // The scheduler runs on UTC, so this lands overnight in the Americas...
    schedule.job(BackfillArtwork).daily_at("07:00").without_overlapping();
}
