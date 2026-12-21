use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("listens", |table| {
            table.index(["artist_name", "release_name"]);
        })
        .await
}
