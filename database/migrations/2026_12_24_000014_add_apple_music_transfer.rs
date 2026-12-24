use laravel::db::Transaction;

/// The second direction of a library transfer: a copy uploaded from Apple Music, matched and added to Spotify.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("library_snapshots", |table| {
            table.string("source").length(16).default("spotify");
            table.string("transfer_status").length(16).nullable();
            table.text("transfer_note").nullable();
            table.timestamp("transfer_resumes_at").nullable();
            // One copy per service, so the two directions don't replace each other.
            table.drop_unique(["user_id"]);
            table.unique(["user_id", "source"]);
        })
        .await?;

    tx.schema()
        .alter("snapshot_playlists", |table| {
            table.string("target_id").nullable();
        })
        .await?;

    tx.schema()
        .alter("snapshot_items", |table| {
            // Empty once looked up and not found.
            table.string("match_id").nullable();
            table.boolean("added").default(false);
            table.index(["library_snapshot_id", "match_id"]);
        })
        .await
}
