use laravel::queue::{Queueable, job};

use crate::actions::snapshot_library::{fail, snapshot_library};
use crate::config::services::Spotify;
use crate::models::LibrarySnapshot;

#[derive(Queueable)]
pub struct SnapshotLibrary {
    pub snapshot_id: i64,
}

#[job(timeout = 30.minutes())]
impl SnapshotLibrary {
    pub async fn handle(self) -> laravel::Result<()> {
        let Some(mut snapshot) = LibrarySnapshot::find(self.snapshot_id).await? else {
            return Ok(());
        };
        if snapshot.status != LibrarySnapshot::RUNNING {
            return Ok(());
        }

        let config = laravel::config().section::<Spotify>().clone();

        snapshot_library(&mut snapshot, &config).await
    }

    async fn failed(self, _error: &laravel::Error) -> laravel::Result<()> {
        if let Some(mut snapshot) = LibrarySnapshot::find(self.snapshot_id).await? {
            fail(
                &mut snapshot,
                "The snapshot stopped unexpectedly. Check the server logs.",
            )
            .await?;
        }

        Ok(())
    }
}
