use std::time::{Duration, Instant};

use laravel::http::client::{self, Backoff, Error};
use laravel::prelude::*;
use laravel::task;
use serde::Deserialize;

use crate::config::services::CoverArt;

const MUSICBRAINZ_SEARCH_URL: &str = "https://musicbrainz.org/ws/2/release-group";
const COVER_ART_ARCHIVE_URL: &str = "https://coverartarchive.org/release-group/{mbid}/front-500";
const ITUNES_SEARCH_URL: &str = "https://itunes.apple.com/search";
// MusicBrainz allows one request per second and iTunes roughly twenty per minute...
const MUSICBRAINZ_INTERVAL: Duration = Duration::from_millis(1_100);
const ITUNES_INTERVAL: Duration = Duration::from_millis(3_100);
const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
// MusicBrainz sheds load with 503s that often outlast a couple of quick retries...
const SEARCH_ATTEMPTS: u32 = 5;

#[derive(Debug)]
pub struct CoverImage {
    pub source: &'static str,
    pub extension: &'static str,
    pub bytes: Vec<u8>,
}

pub struct CoverArtFinder {
    user_agent: String,
    musicbrainz: Throttle,
    itunes: Throttle,
}

impl CoverArtFinder {
    pub fn new(config: &CoverArt) -> Self {
        let interval = |polite: Duration| if config.throttle { polite } else { Duration::ZERO };

        Self {
            user_agent: config.user_agent(),
            musicbrainz: Throttle::every(interval(MUSICBRAINZ_INTERVAL)),
            itunes: Throttle::every(interval(ITUNES_INTERVAL)),
        }
    }

    /// Find a release's front cover, trying the Cover Art Archive before iTunes.
    ///
    /// `Ok(None)` means every source answered and none had the release; an error means the answer is still unknown.
    pub async fn find(&mut self, artist: &str, release: &str) -> Result<Option<CoverImage>, Error> {
        if let Some(image) = self.search_cover_art_archive(artist, release).await? {
            return Ok(Some(image));
        }

        self.search_itunes(artist, release).await
    }

    async fn search_cover_art_archive(&mut self, artist: &str, release: &str) -> Result<Option<CoverImage>, Error> {
        let query = format!(
            "artist:\"{}\" AND releasegroup:\"{}\"",
            lucene_phrase(artist),
            lucene_phrase(&without_qualifiers(release))
        );

        self.musicbrainz.wait().await;
        let search: ReleaseGroupSearch = client::get(MUSICBRAINZ_SEARCH_URL)
            .header("user-agent", &self.user_agent)
            .accept_json()
            .query([("query", query.as_str()), ("fmt", "json"), ("limit", "10")])
            .retry(SEARCH_ATTEMPTS, Backoff::exponential(2.seconds()))
            .await?
            .json()?;

        let Some(group) = closest_match(&search.release_groups, artist, release) else {
            return Ok(None);
        };

        self.download("coverartarchive", &COVER_ART_ARCHIVE_URL.replace("{mbid}", &group.id))
            .await
    }

    async fn search_itunes(&mut self, artist: &str, release: &str) -> Result<Option<CoverImage>, Error> {
        let term = format!("{artist} {}", without_qualifiers(release));

        self.itunes.wait().await;
        let search: ItunesSearch = client::get(ITUNES_SEARCH_URL)
            .header("user-agent", &self.user_agent)
            .query([
                ("term", term.as_str()),
                ("media", "music"),
                ("entity", "album"),
                ("limit", "10"),
            ])
            .retry(SEARCH_ATTEMPTS, Backoff::exponential(2.seconds()))
            .await?
            .json()?;

        let artwork_url =
            closest_match(&search.results, artist, release).and_then(|album| album.artwork_url.as_deref());
        let Some(artwork_url) = artwork_url else {
            return Ok(None);
        };

        self.download("itunes", &artwork_url.replace("100x100bb", "600x600bb"))
            .await
    }

    async fn download(&self, source: &'static str, url: &str) -> Result<Option<CoverImage>, Error> {
        let request = client::get(url)
            .header("user-agent", &self.user_agent)
            .retry(3, Backoff::exponential(1.seconds()))
            .retry_when(|error, _attempt| !is_not_found(error));

        let response = match request.await {
            Ok(response) => response,
            Err(error) if is_not_found(&error) => return Ok(None),
            Err(error) => return Err(error),
        };

        let bytes = response.bytes();
        if bytes.len() > MAX_IMAGE_BYTES {
            return Ok(None);
        }

        Ok(image_extension(bytes).map(|extension| CoverImage {
            source,
            extension,
            bytes: bytes.to_vec(),
        }))
    }
}

struct Throttle {
    interval: Duration,
    last_request: Option<Instant>,
}

impl Throttle {
    fn every(interval: Duration) -> Self {
        Self {
            interval,
            last_request: None,
        }
    }

    async fn wait(&mut self) {
        if let Some(remaining) = self
            .last_request
            .and_then(|last| self.interval.checked_sub(last.elapsed()))
        {
            task::sleep(remaining).await;
        }

        self.last_request = Some(Instant::now());
    }
}

#[derive(Deserialize)]
struct ReleaseGroupSearch {
    #[serde(rename = "release-groups", default)]
    release_groups: Vec<ReleaseGroup>,
}

#[derive(Deserialize)]
struct ReleaseGroup {
    id: String,
    title: String,
    #[serde(rename = "artist-credit", default)]
    artist_credit: Vec<ArtistCredit>,
}

#[derive(Deserialize)]
struct ArtistCredit {
    name: String,
    joinphrase: Option<String>,
}

#[derive(Deserialize)]
struct ItunesSearch {
    #[serde(default)]
    results: Vec<ItunesAlbum>,
}

#[derive(Deserialize)]
struct ItunesAlbum {
    #[serde(rename = "artistName", default)]
    artist_name: String,
    #[serde(rename = "collectionName", default)]
    collection_name: String,
    #[serde(rename = "artworkUrl100")]
    artwork_url: Option<String>,
}

trait Candidate {
    fn artists(&self) -> Vec<String>;
    fn title(&self) -> &str;
}

impl Candidate for ReleaseGroup {
    /// Scrobbles usually carry only the lead artist, so accept either the full credit or its first name.
    fn artists(&self) -> Vec<String> {
        let full_credit = self
            .artist_credit
            .iter()
            .map(|credit| format!("{}{}", credit.name, credit.joinphrase.as_deref().unwrap_or_default()))
            .collect();

        self.artist_credit
            .first()
            .map(|lead| lead.name.clone())
            .into_iter()
            .chain([full_credit])
            .collect()
    }

    fn title(&self) -> &str {
        &self.title
    }
}

impl Candidate for ItunesAlbum {
    fn artists(&self) -> Vec<String> {
        vec![self.artist_name.clone()]
    }

    fn title(&self) -> &str {
        &self.collection_name
    }
}

/// Pick the first candidate by the same artist with the same title, preferring an exact title
/// over one that only matches once qualifiers like "(Deluxe Edition)" are ignored.
fn closest_match<'a, C: Candidate>(candidates: &'a [C], artist: &str, release: &str) -> Option<&'a C> {
    let artist = comparable(artist);
    let by_artist: Vec<&C> = candidates
        .iter()
        .filter(|candidate| candidate.artists().iter().any(|name| comparable(name) == artist))
        .collect();

    let exact = comparable(release);
    let loose = comparable(&without_qualifiers(release));

    by_artist
        .iter()
        .find(|candidate| comparable(candidate.title()) == exact)
        .or_else(|| {
            by_artist
                .iter()
                .find(|candidate| comparable(&without_qualifiers(candidate.title())) == loose)
        })
        .copied()
}

/// Reduce a name to lowercase unaccented words so punctuation and typography differences don't matter.
fn comparable(text: &str) -> String {
    let folded = text.ascii().to_lowercase().replace('&', " and ");
    let words: Vec<&str> = folded
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();

    // Titles made only of symbols, like Sigur Rós's "( )", still need something to compare...
    if words.is_empty() {
        return text.trim().to_lowercase();
    }

    words.join(" ")
}

/// Drop bracketed qualifiers and iTunes' release-type suffixes: "Kid A (Deluxe Edition)" becomes "Kid A".
fn without_qualifiers(title: &str) -> String {
    let mut depth = 0usize;
    let mut plain = String::with_capacity(title.len());

    for ch in title.chars() {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ if depth == 0 => plain.push(ch),
            _ => {}
        }
    }

    let plain = plain.trim();
    let plain = [" - EP", " - Single"]
        .iter()
        .find_map(|suffix| plain.strip_suffix(suffix))
        .unwrap_or(plain)
        .trim();

    if plain.is_empty() {
        return title.trim().to_owned();
    }

    plain.to_owned()
}

fn lucene_phrase(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

fn is_not_found(error: &Error) -> bool {
    matches!(error, Error::Status(response) if response.status() == 404)
}

fn image_extension(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0xFF, 0xD8, 0xFF, ..] => Some("jpg"),
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [b'G', b'I', b'F', b'8', ..] => Some("gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        _ => None,
    }
}
