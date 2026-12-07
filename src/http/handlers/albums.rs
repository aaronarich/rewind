use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::actions::library::album_report;
use crate::models::User;

#[laravel::query]
pub struct AlbumQuery {
    #[default]
    pub artist: String,
    #[default]
    pub name: String,
}

pub async fn show(
    Params(username): Params<String>,
    Query(query): Query<AlbumQuery>,
    auth: Auth<User>,
) -> laravel::Result<Page> {
    let owner = User::find_visible_to(&username, auth.user().await?.as_ref()).await?;
    let Some(report) = album_report(owner.id, &query.artist, &query.name).await? else {
        laravel::abort!(404);
    };

    let artist = report.artist_name.clone();
    let album = report.release_name.clone();

    Ok(inertia::render(
        "Album",
        props! {
            owner => json!({ "username": owner.username, "name": owner.name }),
            artist,
            album,
            report,
        },
    ))
}
