use std::path::PathBuf;
use std::time::Instant;

use laravel::console::{Console, command};
use laravel::db;
use laravel::model::FoundOrCreated;
use laravel::time::{Timestamp, civil};
use serde_json::Value;

use crate::models::{Listen, NewListen, User};

const MAX_FIELD_LEN: usize = 255;
const MAX_EXTERNAL_ID_LEN: usize = 128;
const BULK_TX_CHUNK: usize = 5_000;
const BULK_INSERT_BATCH: usize = 500;
const CROSS_SOURCE_CHUNK: usize = 500;
const MIN_VALID_UNIX_SECS: i64 = 946_684_800; // 2000-01-01T00:00:00Z
const MAX_VALID_UNIX_SECS: i64 = 4_102_444_800; // 2100-01-01T00:00:00Z

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastFmEntry {
    pub artist_name: String,
    pub track_name: String,
    pub release_name: Option<String>,
    pub external_id: Option<String>,
    pub played_at: Timestamp,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct LastFmImportOutcome {
    pub recorded: usize,
    pub duplicates: usize,
    pub skipped: usize,
}

#[derive(Clone)]
struct BulkListenRow {
    user_id: i64,
    artist_name: String,
    track_name: String,
    release_name: Option<String>,
    external_id: Option<String>,
    source: String,
    played_at: Timestamp,
    created_at: Timestamp,
    updated_at: Timestamp,
}

/// Parse a Last.fm export file (CSV or JSON) into normalized entries plus count of skipped/invalid rows.
pub fn parse_lastfm_export(content: &str) -> Result<(Vec<LastFmEntry>, usize), String> {
    let trimmed = content.trim_start_matches('\u{feff}').trim_start();
    if trimmed.is_empty() {
        return Ok((Vec::new(), 0));
    }

    if trimmed.starts_with('[') || trimmed.starts_with('{') {
        parse_lastfm_json(trimmed)
    } else {
        Ok(parse_lastfm_csv(trimmed))
    }
}

/// Bulk-import parsed Last.fm entries into `listens`.
///
/// By default uses multi-row `INSERT ... ON CONFLICT DO NOTHING` in 5,000-row transactions
/// so 200k+ scrobble archives import in a few seconds while keeping `raw_payload` NULL.
pub async fn import_lastfm_entries(
    user_id: i64,
    entries: Vec<LastFmEntry>,
    cross_source_dedup: bool,
) -> laravel::Result<LastFmImportOutcome> {
    if entries.is_empty() {
        return Ok(LastFmImportOutcome::default());
    }

    let mut outcome = LastFmImportOutcome::default();

    if cross_source_dedup {
        for chunk in entries.chunks(CROSS_SOURCE_CHUNK) {
            let chunk_vec = chunk.to_vec();
            let (recorded, duplicates) = db::transaction_with_attempts(3, async |_tx| {
                let mut recorded = 0usize;
                let mut duplicates = 0usize;

                for entry in chunk_vec.clone() {
                    let listen = NewListen {
                        user_id,
                        artist_name: entry.artist_name,
                        track_name: entry.track_name,
                        release_name: entry.release_name,
                        duration_ms: None,
                        isrc: None,
                        external_id: entry.external_id,
                        source: "lastfm_import".to_owned(),
                        played_at: entry.played_at,
                        artwork_url: None,
                        raw_payload: None,
                    };

                    match Listen::record(listen).await? {
                        FoundOrCreated::Created(_) => recorded += 1,
                        FoundOrCreated::Found(_) => duplicates += 1,
                    }
                }

                Ok((recorded, duplicates))
            })
            .await?;

            outcome.recorded += recorded;
            outcome.duplicates += duplicates;
        }

        return Ok(outcome);
    }

    let now = laravel::now().timestamp();

    for tx_chunk in entries.chunks(BULK_TX_CHUNK) {
        let rows: Vec<BulkListenRow> = tx_chunk
            .iter()
            .map(|entry| BulkListenRow {
                user_id,
                artist_name: entry.artist_name.clone(),
                track_name: entry.track_name.clone(),
                release_name: entry.release_name.clone(),
                external_id: entry.external_id.clone(),
                source: "lastfm_import".to_owned(),
                played_at: entry.played_at,
                created_at: now,
                updated_at: now,
            })
            .collect();

        let (recorded, duplicates) = db::transaction_with_attempts(3, async |_tx| {
            let mut recorded = 0usize;
            let mut duplicates = 0usize;

            for batch in rows.chunks(BULK_INSERT_BATCH) {
                let result = db::query!(
                    "INSERT INTO listens (
                        user_id, artist_name, track_name, release_name, external_id, source, played_at, created_at, updated_at
                    ) VALUES {
                        ...batch(user_id, artist_name, track_name, release_name, external_id, source, played_at, created_at, updated_at)
                    } ON CONFLICT (user_id, played_at, artist_name, track_name) DO NOTHING"
                )
                .insert()
                .await?;

                let inserted = usize::try_from(result.rows_affected()).unwrap_or(0);
                recorded += inserted;
                duplicates += batch.len().saturating_sub(inserted);
            }

            Ok((recorded, duplicates))
        })
        .await?;

        outcome.recorded += recorded;
        outcome.duplicates += duplicates;
    }

    Ok(outcome)
}

/// Import a Last.fm scrobble archive (CSV or JSON) for a user.
#[command("rewind:import-lastfm")]
pub async fn import_lastfm(
    /// Username of the Rewind account to import plays into.
    username: String,
    /// Path to a Last.fm CSV or JSON export file.
    path: PathBuf,
    /// Run fuzzy cross-source deduplication against existing scrobbles (slower; only needed for incremental overlaps).
    #[arg(long)]
    cross_source_dedup: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let normalized_username = username.trim().to_lowercase();

    let Some(user) = User::first_where(User::username.eq(&normalized_username)).await? else {
        console.error(format!("No user found with username `{normalized_username}`."));
        return Ok(1);
    };

    let started = Instant::now();
    let content = tokio::fs::read_to_string(&path).await?;
    let (entries, parse_skipped) = match parse_lastfm_export(&content) {
        Ok(parsed) => parsed,
        Err(message) => {
            console.error(format!("Could not parse Last.fm export: {message}"));
            return Ok(1);
        }
    };

    let mut outcome = import_lastfm_entries(user.id, entries, cross_source_dedup).await?;
    outcome.skipped += parse_skipped;

    let elapsed = started.elapsed().as_secs_f64();
    console.success(format!(
        "Imported {} listens for @{normalized_username} ({} duplicates, {} skipped) in {:.2}s.",
        outcome.recorded, outcome.duplicates, outcome.skipped, elapsed
    ));

    Ok(0)
}

#[derive(Debug, Default)]
struct CsvColumns {
    artist: usize,
    track: usize,
    album: Option<usize>,
    date: usize,
    uts: Option<usize>,
    mbid: Option<usize>,
}

fn parse_lastfm_csv(content: &str) -> (Vec<LastFmEntry>, usize) {
    let delimiter = detect_csv_delimiter(content);
    let rows = parse_rfc4180_csv(content, delimiter);
    if rows.is_empty() {
        return (Vec::new(), 0);
    }

    let (columns, start_row) = detect_csv_columns(&rows[0]);
    let mut entries = Vec::with_capacity(rows.len().saturating_sub(start_row));
    let mut skipped = 0usize;

    for row in &rows[start_row..] {
        if row.iter().all(|cell| cell.trim().is_empty()) {
            continue;
        }

        let artist = row.get(columns.artist).and_then(|v| clean_bounded(v, MAX_FIELD_LEN));
        let track = row.get(columns.track).and_then(|v| clean_bounded(v, MAX_FIELD_LEN));
        let release = columns
            .album
            .and_then(|idx| row.get(idx))
            .and_then(|v| clean_bounded(v, MAX_FIELD_LEN));
        let external_id = columns
            .mbid
            .and_then(|idx| row.get(idx))
            .and_then(|v| clean_bounded(v, MAX_EXTERNAL_ID_LEN));

        let played_at = columns
            .uts
            .and_then(|idx| row.get(idx))
            .and_then(|v| parse_lastfm_timestamp(v))
            .or_else(|| row.get(columns.date).and_then(|v| parse_lastfm_timestamp(v)));

        match (artist, track, played_at) {
            (Some(artist_name), Some(track_name), Some(played_at)) => entries.push(LastFmEntry {
                artist_name,
                track_name,
                release_name: release,
                external_id,
                played_at,
            }),
            _ => skipped += 1,
        }
    }

    (entries, skipped)
}

fn detect_csv_delimiter(content: &str) -> char {
    let first_line = content.lines().next().unwrap_or_default();
    let mut in_quotes = false;
    let mut commas = 0usize;
    let mut semicolons = 0usize;

    for ch in first_line.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => commas += 1,
            ';' if !in_quotes => semicolons += 1,
            _ => {}
        }
    }

    if semicolons > commas { ';' } else { ',' }
}

fn detect_csv_columns(first_row: &[String]) -> (CsvColumns, usize) {
    let lowered: Vec<String> = first_row.iter().map(|cell| cell.trim().to_lowercase()).collect();

    let find_any = |names: &[&str]| -> Option<usize> {
        lowered
            .iter()
            .position(|col| names.iter().any(|candidate| col == candidate))
    };

    let artist = find_any(&["artist", "artist_name", "artist name"]);
    let track = find_any(&["track", "track_name", "track name", "song", "name", "title"]);
    // Also match lastfmstats.com's `Date#<username>` header.
    let date = find_any(&["date", "utc_time", "played_at", "timestamp", "time", "listened_at"])
        .or_else(|| lowered.iter().position(|col| col.starts_with("date#")));
    let uts = find_any(&["uts", "unix", "unix_timestamp", "date_uts"]);

    if let (Some(artist), Some(track), Some(primary_time)) = (artist, track, date.or(uts)) {
        let album = find_any(&["album", "album_name", "album name", "release", "release_name"]);
        let mbid = find_any(&["track_mbid", "mbid", "recording_mbid"]);
        return (
            CsvColumns {
                artist,
                track,
                album,
                date: primary_time,
                uts,
                mbid,
            },
            1,
        );
    }

    // Headerless fallback: benjaminbenben.com/lastfm-to-csv uses `artist,album,track,date`.
    if first_row.len() == 3 {
        (
            CsvColumns {
                artist: 0,
                track: 1,
                album: None,
                date: 2,
                uts: None,
                mbid: None,
            },
            0,
        )
    } else {
        (
            CsvColumns {
                artist: 0,
                album: Some(1),
                track: 2,
                date: 3,
                uts: None,
                mbid: None,
            },
            0,
        )
    }
}

fn parse_rfc4180_csv(input: &str, delimiter: char) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut chars = input.chars().peekable();
    let mut in_quotes = false;

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(ch);
            }
        } else if ch == '"' && field.is_empty() {
            in_quotes = true;
        } else if ch == delimiter {
            row.push(std::mem::take(&mut field));
        } else if ch == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            row.push(std::mem::take(&mut field));
            rows.push(std::mem::take(&mut row));
        } else if ch == '\n' {
            row.push(std::mem::take(&mut field));
            rows.push(std::mem::take(&mut row));
        } else {
            field.push(ch);
        }
    }

    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }

    rows
}

fn parse_lastfm_json(content: &str) -> Result<(Vec<LastFmEntry>, usize), String> {
    let root: Value = serde_json::from_str(content).map_err(|error| error.to_string())?;
    let mut raw_items = Vec::new();
    collect_json_tracks(&root, &mut raw_items);

    let mut entries = Vec::with_capacity(raw_items.len());
    let mut skipped = 0usize;

    for item in raw_items {
        if item.get("@attr").and_then(|attr| attr.get("nowplaying")).is_some() {
            skipped += 1;
            continue;
        }

        let artist = extract_json_text(item, &["artist", "artist_name"]).and_then(|v| clean_bounded(v, MAX_FIELD_LEN));
        let track =
            extract_json_text(item, &["name", "track", "track_name"]).and_then(|v| clean_bounded(v, MAX_FIELD_LEN));
        let release = extract_json_text(item, &["album", "release_name"]).and_then(|v| clean_bounded(v, MAX_FIELD_LEN));
        let external_id =
            extract_json_text(item, &["mbid", "track_mbid"]).and_then(|v| clean_bounded(v, MAX_EXTERNAL_ID_LEN));
        let played_at = extract_json_timestamp(item);

        match (artist, track, played_at) {
            (Some(artist_name), Some(track_name), Some(played_at)) => entries.push(LastFmEntry {
                artist_name,
                track_name,
                release_name: release,
                external_id,
                played_at,
            }),
            _ => skipped += 1,
        }
    }

    Ok((entries, skipped))
}

fn collect_json_tracks<'a>(value: &'a Value, out: &mut Vec<&'a Value>) {
    match value {
        Value::Array(items) => {
            for item in items {
                if item.get("recenttracks").is_some()
                    || item.get("scrobbles").is_some()
                    || item.get("tracks").is_some()
                    || item.is_array()
                {
                    collect_json_tracks(item, out);
                } else if item.is_object() {
                    out.push(item);
                }
            }
        }
        Value::Object(map) => {
            if let Some(recent) = map.get("recenttracks")
                && let Some(track) = recent.get("track")
            {
                collect_json_tracks(track, out);
                return;
            }
            for key in ["scrobbles", "tracks", "listens", "track"] {
                if let Some(nested) = map.get(key)
                    && nested.is_array()
                {
                    collect_json_tracks(nested, out);
                    return;
                }
            }
            out.push(value);
        }
        _ => {}
    }
}

fn extract_json_text<'a>(item: &'a Value, keys: &[&str]) -> Option<&'a str> {
    for key in keys {
        let Some(field) = item.get(*key) else {
            continue;
        };
        if let Some(s) = field.as_str() {
            return Some(s);
        }
        if let Some(s) = field.get("#text").and_then(Value::as_str) {
            return Some(s);
        }
        if let Some(s) = field.get("name").and_then(Value::as_str) {
            return Some(s);
        }
    }
    None
}

fn extract_json_timestamp(item: &Value) -> Option<Timestamp> {
    if let Some(date_obj) = item.get("date").and_then(Value::as_object) {
        if let Some(uts) = date_obj.get("uts")
            && let Some(ts) = parse_json_time_value(uts)
        {
            return Some(ts);
        }
        if let Some(text) = date_obj.get("#text").and_then(Value::as_str)
            && let Some(ts) = parse_lastfm_timestamp(text)
        {
            return Some(ts);
        }
    }

    for key in ["uts", "date", "timestamp", "played_at", "listened_at"] {
        if let Some(val) = item.get(key)
            && let Some(ts) = parse_json_time_value(val)
        {
            return Some(ts);
        }
    }

    None
}

fn parse_json_time_value(val: &Value) -> Option<Timestamp> {
    if let Some(num) = val.as_i64() {
        return unix_to_timestamp(num);
    }
    val.as_str().and_then(parse_lastfm_timestamp)
}

pub fn parse_lastfm_timestamp(raw: &str) -> Option<Timestamp> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Ok(num) = trimmed.parse::<i64>() {
        return unix_to_timestamp(num);
    }

    if let Ok(ts) = trimmed.parse::<Timestamp>() {
        return validate_timestamp(ts);
    }

    for pattern in [
        "%d %b %Y %H:%M",
        "%d %b %Y, %H:%M",
        "%d %b %Y %H:%M:%S",
        "%d %b %Y, %H:%M:%S",
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%d %H:%M",
        "%d %B %Y %H:%M",
    ] {
        if let Ok(dt) = civil::DateTime::strptime(pattern, trimmed)
            && let Ok(zoned) = dt.in_tz("UTC")
        {
            return validate_timestamp(zoned.timestamp());
        }
    }

    None
}

fn unix_to_timestamp(num: i64) -> Option<Timestamp> {
    let secs = if num >= 1_000_000_000_000 { num / 1_000 } else { num };

    if !(MIN_VALID_UNIX_SECS..=MAX_VALID_UNIX_SECS).contains(&secs) {
        return None;
    }

    Timestamp::from_second(secs).ok()
}

fn validate_timestamp(ts: Timestamp) -> Option<Timestamp> {
    let secs = ts.as_second();
    if (MIN_VALID_UNIX_SECS..=MAX_VALID_UNIX_SECS).contains(&secs) {
        Some(ts)
    } else {
        None
    }
}

fn clean_bounded(value: &str, max_len: usize) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }

    Some(trimmed.chars().take(max_len).collect())
}
