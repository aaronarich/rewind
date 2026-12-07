use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::actions::library::track_report;
use crate::models::User;

#[laravel::query]
pub struct TrackQuery {
    #[default]
    pub artist: String,
    #[default]
    pub name: String,
}

pub async fn show(
    Params(username): Params<String>,
    Query(query): Query<TrackQuery>,
    auth: Auth<User>,
) -> laravel::Result<Page> {
    let owner = User::find_visible_to(&username, auth.user().await?.as_ref()).await?;
    let Some(report) = track_report(owner.id, &query.artist, &query.name).await? else {
        laravel::abort!(404);
    };

    let artist = report.artist_name.clone();
    let track = report.track_name.clone();

    Ok(inertia::render(
        "Track",
        props! {
            owner => json!({ "username": owner.username, "name": owner.name }),
            artist,
            track,
            report,
        },
    ))
}
