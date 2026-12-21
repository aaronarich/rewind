use laravel::config::Section;
use laravel::console::{Console, command};

use crate::actions::artwork::{BackfillOptions, BackfillOutcome, Lookup, backfill};
use crate::config::services::{CoverArt, Spotify};

const SUMMARY_EVERY: usize = 100;

/// Find and cache album artwork for listens that don't have any.
#[command("rewind:backfill-artwork")]
pub async fn backfill_artwork(
    /// Stop after looking up this many releases, most played first.
    #[arg(long, value_name = "RELEASES")]
    limit: Option<usize>,
    /// Look up releases again even when a recent lookup found nothing.
    #[arg(long)]
    retry_missing: bool,
    cover_art: Section<CoverArt>,
    spotify: Section<Spotify>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let options = BackfillOptions { limit, retry_missing };

    let outcome = backfill(&cover_art, &spotify, options, |release, lookup, outcome| {
        let done = looked_up(outcome);
        let result = match lookup {
            Lookup::Found { source } => format!("found on {source}"),
            Lookup::Missing => "no artwork found".to_owned(),
            Lookup::Skipped => "skipped while Spotify is rate limited".to_owned(),
            Lookup::Failed(error) => format!("lookup failed: {error}"),
        };
        console.verbose(format!(
            "[{done}/{}] {} — {}: {result}",
            outcome.lookups, release.artist_name, release.release_name
        ));

        if done.is_multiple_of(SUMMARY_EVERY) && done < outcome.lookups {
            console.info(format!("{done}/{} looked up ({}).", outcome.lookups, tally(outcome)));
        }
    })
    .await?;

    let Some(outcome) = outcome else {
        console.warn("Another artwork backfill is already running.");
        return Ok(1);
    };

    let summary = format!(
        "Looked up {} releases ({}) and updated {} listens.",
        looked_up(&outcome),
        tally(&outcome),
        outcome.listens_updated
    );

    if outcome.aborted {
        console.error(format!("Stopped early after repeated lookup failures. {summary}"));
        return Ok(1);
    }

    console.success(summary);
    if outcome.deferred > 0 {
        console.info(format!("{} releases are left for a later run.", outcome.deferred));
    }

    Ok(0)
}

fn looked_up(outcome: &BackfillOutcome) -> usize {
    outcome.found + outcome.missing + outcome.failed + outcome.skipped
}

fn tally(outcome: &BackfillOutcome) -> String {
    let tally = format!(
        "{} found, {} missing, {} failed",
        outcome.found, outcome.missing, outcome.failed
    );

    if outcome.skipped == 0 {
        tally
    } else {
        format!("{tally}, {} skipped while Spotify was rate limited", outcome.skipped)
    }
}
