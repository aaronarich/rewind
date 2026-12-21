use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("listens", |table| {
            table.index(["user_id", "artist_name", "track_name"]);
            table.index(["user_id", "artist_name", "release_name"]);
        })
        .await
}
