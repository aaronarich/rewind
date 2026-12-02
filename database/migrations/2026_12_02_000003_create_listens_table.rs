use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("listens", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("artist_name");
            table.string("track_name");
            table.string("release_name").nullable();
            table.big_integer("duration_ms").nullable();
            table.string("isrc").length(32).nullable();
            table.string("external_id").nullable();
            table.string("source").length(32);
            table.timestamp("played_at");
            table.text("artwork_url").nullable();
            table.json("raw_payload").nullable();
            table.timestamps();

            table.unique(["user_id", "played_at", "artist_name", "track_name"]);
            table.index(["user_id", "played_at"]);
            table.index(["user_id", "artist_name"]);
            table.index(["user_id", "isrc", "played_at"]);
        })
        .await
}
