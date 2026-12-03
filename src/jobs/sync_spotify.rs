use laravel::queue::{Queueable, job};

use crate::actions::sync_spotify::sync_spotify_connection;
use crate::config::services::Spotify;
use crate::models::SpotifyConnection;

#[derive(Queueable)]
pub struct SyncSpotifyConnection {
    pub connection_id: i64,
}

#[job]
impl SyncSpotifyConnection {
    pub async fn handle(self) -> laravel::Result<()> {
        let Some(connection) = SpotifyConnection::find(self.connection_id).await? else {
            return Ok(());
        };

        let config = laravel::config().section::<Spotify>().clone();

        sync_spotify_connection(connection, &config).await?;

        Ok(())
    }
}
