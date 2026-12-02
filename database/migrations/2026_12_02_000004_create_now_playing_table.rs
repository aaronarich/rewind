use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("now_playing", |table| {
            table.id();
            table.foreign_id("user_id").unique().constrained().cascade_on_delete();
            table.string("artist_name");
            table.string("track_name");
            table.string("release_name").nullable();
            table.big_integer("duration_ms").nullable();
            table.string("source").length(32);
            table.text("artwork_url").nullable();
            table.timestamp("started_at");
            table.timestamp("expires_at");
            table.timestamps();
        })
        .await
}
