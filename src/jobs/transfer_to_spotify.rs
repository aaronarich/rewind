use laravel::cache;
use laravel::prelude::*;
use laravel::queue::{Attempt, Queueable, job};

use crate::actions::transfer_to_spotify::{Step, fail, transfer_to_spotify};
use crate::config::services::Spotify;
use crate::models::LibrarySnapshot;

/// Matches or saves an uploaded library, a piece at a time.
#[derive(Queueable)]
pub struct TransferToSpotify {
    pub snapshot_id: i64,
}

#[job(timeout = 30.minutes(), retry_for = 7.days(), max_errors = 10, backoff = 1.minutes())]
impl TransferToSpotify {
    pub async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        let Some(mut snapshot) = LibrarySnapshot::find(self.snapshot_id).await? else {
            return Ok(());
        };
        let config = laravel::config().section::<Spotify>().clone();

        // Two runs over one upload would make every playlist twice.
        let lock = cache::lock(&format!("spotify-transfer:{}", snapshot.id), 31.minutes())?;
        let step = lock
            .get(async || transfer_to_spotify(&mut snapshot, &config).await)
            .await?;

        match step {
            Some(Step::Finished) => {}
            Some(Step::Again(delay)) => attempt.release((delay.as_secs().max(1) as i64).seconds()),
            None => attempt.release(5.minutes()),
        }

        Ok(())
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        if let Some(mut snapshot) = LibrarySnapshot::find(self.snapshot_id).await? {
            tracing::warn!(snapshot_id = snapshot.id, error = %error, "library upload to Spotify failed");
            fail(
                &mut snapshot,
                "Something went wrong. Try again to carry on where it stopped.",
            )
            .await?;
        }

        Ok(())
    }
}
