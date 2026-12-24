use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("library_snapshots", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("status").length(16);
            table.text("error").nullable();
            table.timestamp("completed_at").nullable();
            table.timestamps();

            table.unique(["user_id"]);
        })
        .await?;

    tx.schema()
        .create("snapshot_playlists", |table| {
            table.id();
            table.foreign_id("library_snapshot_id").constrained().cascade_on_delete();
            table.string("external_id");
            table.string("name");
            table.text("description").nullable();
            // Spotify only hands over the songs of playlists you own or collaborate on.
            table.boolean("readable");
            table.big_integer("reported_total");
            table.timestamps();

            table.index(["library_snapshot_id"]);
        })
        .await?;

    tx.schema()
        .create("snapshot_items", |table| {
            table.id();
            table.foreign_id("library_snapshot_id").constrained().cascade_on_delete();
            table.foreign_id("snapshot_playlist_id").nullable().constrained().cascade_on_delete();
            table.string("kind").length(16);
            table.big_integer("position");
            table.string("external_id").nullable();
            table.string("isrc").length(32).nullable();
            table.string("name");
            table.string("artist_name").nullable();
            table.string("album_name").nullable();
            table.string("added_at").length(32).nullable();
            table.timestamps();

            table.index(["library_snapshot_id", "kind"]);
            table.index(["snapshot_playlist_id"]);
        })
        .await
}
