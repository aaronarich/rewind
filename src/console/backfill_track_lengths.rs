use laravel::config::Section;
use laravel::console::{Console, command};

use crate::actions::artwork::BackfillOptions;
use crate::actions::track_lengths::{LengthsLookup, LengthsOutcome, backfill_track_lengths};
use crate::config::services::{CoverArt, Spotify};

const SUMMARY_EVERY: usize = 100;

/// Look up how long tracks run for listens that have no length, so listening time counts them.
#[command("rewind:backfill-track-lengths")]
pub async fn backfill_lengths(
    /// Stop after looking up this many releases, most played first.
    #[arg(long, value_name = "RELEASES")]
    limit: Option<usize>,
    /// Look up releases again even when they were checked recently.
    #[arg(long)]
    retry_missing: bool,
    cover_art: Section<CoverArt>,
    spotify: Section<Spotify>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let options = BackfillOptions { limit, retry_missing };

    let outcome = backfill_track_lengths(&cover_art, &spotify, options, |release, lookup, outcome| {
        let done = looked_up(outcome);
        let result = match lookup {
            LengthsLookup::Found {
                source,
                matched,
                wanted,
            } => format!("{matched}/{wanted} tracks from {source}"),
            LengthsLookup::Missing => "no lengths found".to_owned(),
            LengthsLookup::Skipped => "skipped while Spotify is rate limited".to_owned(),
            LengthsLookup::Failed(error) => format!("lookup failed: {error}"),
        };
        console.verbose(format!(
            "[{done}/{}] {} — {}: {result}",
            outcome.lookups, release.artist_name, release.release_name
        ));

        if done.is_multiple_of(SUMMARY_EVERY) && done < outcome.lookups {
            console.info(format!(
                "{done}/{} looked up ({}), {} listens updated.",
                outcome.lookups,
                tally(outcome),
                outcome.listens_updated
            ));
        }
    })
    .await?;

    let Some(outcome) = outcome else {
        console.warn("Another backfill is already running.");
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

fn looked_up(outcome: &LengthsOutcome) -> usize {
    outcome.found + outcome.missing + outcome.failed + outcome.skipped
}

fn tally(outcome: &LengthsOutcome) -> String {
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
