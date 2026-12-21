use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("spotify_connections", |table| {
            table.text("scopes").nullable();
        })
        .await
}
