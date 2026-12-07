use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("spotify_connections", |table| {
            table.text("scopes").nullable();
        })
        .await
}
