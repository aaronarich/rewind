use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{Listen, User};

const PER_PAGE: u64 = 25;

#[laravel::query]
pub struct HistoryQuery {
    #[default]
    pub q: String,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u64,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<HistoryQuery>,
) -> laravel::Result<Page> {
    let search = filters.q.trim().to_owned();

    let base = Listen::query()
        .filter(Listen::user_id.eq(user.id))
        .when(!search.is_empty(), |query| {
            query.filter(
                Listen::artist_name.contains(&search)
                    | Listen::track_name.contains(&search)
                    | Listen::release_name.contains(&search),
            )
        });

    let total = base.count().await?;
    let listens = base
        .order_by(Listen::played_at.desc())
        .order_by(Listen::id.desc())
        .for_page(filters.page, PER_PAGE)
        .get()
        .await?;

    let has_more = filters.page * PER_PAGE < total;

    Ok(inertia::render(
        "History",
        props! {
            listens,
            search,
            page => filters.page,
            per_page => PER_PAGE,
            total,
            has_more,
        },
    ))
}
