mod backfill_artwork;
mod backfill_track_lengths;
pub mod create_user;
pub mod import_lastfm;
pub mod import_spotify;
mod inspire;
mod set_avatar;
mod sync_spotify;

use laravel::schedule::{self, Schedule};

use crate::actions::sync_spotify::poll_spotify_connections;
use crate::config::services::Spotify;
use crate::jobs::{BackfillArtwork, BackfillTrackLengths};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    // Spotify has no push API, so near-real-time now-playing means asking often. One request per account every
    // ten seconds is far below its rate limits, and the scheduler skips a tick while the previous one is running.
    schedule.call(poll_spotify).name("spotify-poll").every_ten_seconds();

    // The scheduler runs on UTC, so this lands overnight in the Americas...
    schedule.job(BackfillArtwork).daily_at("07:00").without_overlapping();
    // An hour later, because the two share a lock and whichever finds it taken skips its run.
    schedule
        .job(BackfillTrackLengths)
        .daily_at("08:00")
        .without_overlapping();
}

pub async fn poll_spotify() -> laravel::Result<()> {
    let config = laravel::config().section::<Spotify>().clone();

    poll_spotify_connections(&config).await
}
