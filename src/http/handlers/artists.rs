use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::actions::library::artist_report;
use crate::models::User;

#[laravel::query]
pub struct ArtistQuery {
    #[default]
    pub name: String,
    pub year: Option<i16>,
}

pub async fn show(
    Params(username): Params<String>,
    Query(query): Query<ArtistQuery>,
    auth: Auth<User>,
) -> laravel::Result<Page> {
    let owner = User::find_visible_to(&username, auth.user().await?.as_ref()).await?;
    let Some(report) = artist_report(owner.id, &query.name, query.year).await? else {
        laravel::abort!(404);
    };

    let artist = report.artist_name.clone();
    let year = report.year;

    Ok(inertia::render(
        "Artist",
        props! {
            owner => json!({ "username": owner.username, "name": owner.name }),
            artist,
            year,
            report,
        },
    ))
}
