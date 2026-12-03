use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("artworks", |table| {
            table.id();
            table.string("release_key").length(64).unique();
            table.string("artist_name");
            table.string("release_name");
            table.string("path").nullable();
            table.string("source").length(32).nullable();
            table.timestamp("checked_at");
            table.timestamps();
        })
        .await
}
