use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("spotify_connections", |table| {
            table.id();
            table.foreign_id("user_id").unique().constrained().cascade_on_delete();
            table.string("spotify_user_id").nullable();
            table.string("display_name").nullable();
            table.text("access_token");
            table.text("refresh_token");
            table.timestamp("expires_at");
            table.big_integer("last_cursor_ms").nullable();
            table.timestamp("last_synced_at").nullable();
            table.text("last_error").nullable();
            table.boolean("needs_reauth").default(false);
            table.timestamps();
        })
        .await
}
