use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("DROP INDEX IF EXISTS listens_user_id_artist_name_track_name_index")
        .statement()
        .await?;
    tx.query("DROP INDEX IF EXISTS listens_user_id_artist_name_release_name_index")
        .statement()
        .await?;
    tx.query(
        "CREATE INDEX listens_user_id_artist_track_nocase_index
         ON listens (user_id, artist_name COLLATE NOCASE, track_name COLLATE NOCASE)",
    )
    .statement()
    .await?;
    tx.query(
        "CREATE INDEX listens_user_id_artist_release_nocase_index
         ON listens (user_id, artist_name COLLATE NOCASE, release_name COLLATE NOCASE)",
    )
    .statement()
    .await?;

    Ok(())
}
