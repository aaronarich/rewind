use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan, civil};
use serde::Serialize;

use crate::actions::stats::profile_summary_cached;
use crate::models::{Listen, User};

const PER_PAGE: u64 = 25;

#[laravel::query]
pub struct HistoryQuery {
    #[default]
    pub q: String,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u64,
    pub year: Option<i16>,
    pub month: Option<i8>,
    pub day: Option<i8>,
    /// The viewer's IANA time zone, so a day starts at their midnight instead of UTC's.
    pub tz: Option<String>,
}

/// A year, a month of a year, or a single day.
#[derive(Clone, Copy, Serialize)]
struct Period {
    year: i16,
    month: Option<i8>,
    day: Option<i8>,
}

impl Period {
    /// A month needs its year and a day needs its month; anything that is not a real date is no period at all.
    fn from_query(filters: &HistoryQuery) -> Option<Self> {
        let period = Self {
            year: filters.year?,
            month: filters.month,
            day: filters.day.filter(|_| filters.month.is_some()),
        };

        period.start().map(|_| period)
    }

    fn start(self) -> Option<civil::Date> {
        civil::Date::new(self.year, self.month.unwrap_or(1), self.day.unwrap_or(1)).ok()
    }

    fn bounds(self, tz: &str) -> Option<(Timestamp, Timestamp)> {
        let start = self.start()?;
        let length = match (self.month, self.day) {
            (None, _) => 1.year(),
            (Some(_), None) => 1.month(),
            (Some(_), Some(_)) => 1.day(),
        };
        let end = start.checked_add(length).ok()?;

        Some((start.in_tz(tz).ok()?.timestamp(), end.in_tz(tz).ok()?.timestamp()))
    }
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<HistoryQuery>,
) -> laravel::Result<Page> {
    let search = filters.q.trim().to_owned();
    let period = Period::from_query(&filters);
    let bounds = period.and_then(|period| {
        let tz = filters.tz.as_deref().unwrap_or("UTC");
        period.bounds(tz).or_else(|| period.bounds("UTC"))
    });

    let base = Listen::query()
        .filter(Listen::user_id.eq(user.id))
        .when_some(bounds, |query, (start, end)| {
            query.filter(Listen::played_at.ge(start) & Listen::played_at.lt(end))
        })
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
    let first_listen_at = profile_summary_cached(user.id).await?.first_listen_at;

    Ok(inertia::render(
        "History",
        props! {
            listens,
            search,
            period => bounds.and(period),
            first_listen_at,
            page => filters.page,
            per_page => PER_PAGE,
            total,
            has_more,
        },
    ))
}
