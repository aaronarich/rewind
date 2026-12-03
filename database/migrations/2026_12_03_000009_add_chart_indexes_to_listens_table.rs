use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("listens", |table| {
            table.index(["user_id", "artist_name", "track_name"]);
            table.index(["user_id", "artist_name", "release_name"]);
        })
        .await
}
