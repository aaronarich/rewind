pub mod create_user;
pub mod import_lastfm;
pub mod import_spotify;
mod inspire;
mod sync_spotify;

use laravel::schedule::{self, Schedule};

use crate::jobs::SyncAllSpotifyConnections;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule
        .job(SyncAllSpotifyConnections)
        .every_fifteen_minutes()
        .without_overlapping();
}
