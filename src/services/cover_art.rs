use std::time::{Duration, Instant};

use laravel::http::client::{self, Backoff, Error};
use laravel::prelude::*;
use laravel::{cache, task};
use serde::Deserialize;

use crate::config::services::{CoverArt, Spotify};
use crate::services::spotify::{self, SpotifyAlbum, SpotifyAlbumTrack, SpotifyError};

const MUSICBRAINZ_SEARCH_URL: &str = "https://musicbrainz.org/ws/2/release-group";
const COVER_ART_ARCHIVE_URL: &str = "https://coverartarchive.org/release-group/{mbid}/front-500";
const ITUNES_SEARCH_URL: &str = "https://itunes.apple.com/search";
// MusicBrainz allows one request per second and iTunes roughly twenty per minute...
pub(crate) const MUSICBRAINZ_INTERVAL: Duration = Duration::from_millis(1_100);
const ITUNES_INTERVAL: Duration = Duration::from_millis(3_100);
// Spotify publishes no numbers and answers steady use with lockouts that last hours, so it is asked slowly.
pub(crate) const SPOTIFY_INTERVAL: Duration = Duration::from_millis(5_000);
// Shared through the cache, so every backfill run and nightly job leaves Spotify alone until a lockout ends.
const SPOTIFY_RATE_LIMIT_KEY: &str = "spotify-catalog-rate-limited";
const SPOTIFY_DAILY_COUNT_KEY: &str = "spotify-catalog-requests";
// For a 429 without a `Retry-After` header.
const SPOTIFY_DEFAULT_PAUSE: Duration = Duration::from_secs(15 * 60);
const SPOTIFY_PAUSE_MARGIN: Duration = Duration::from_secs(60);
const SPOTIFY_LONGEST_PAUSE: Duration = Duration::from_secs(24 * 60 * 60);
const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
// MusicBrainz sheds load with 503s that often outlast a couple of quick retries...
pub(crate) const SEARCH_ATTEMPTS: u32 = 5;

#[derive(Debug)]
pub struct CoverImage {
    pub source: &'static str,
    pub extension: &'static str,
    pub bytes: Vec<u8>,
}

/// A lookup that couldn't get an answer, so the release should be tried again on a later run.
#[derive(Debug, thiserror::Error)]
pub enum LookupError {
    #[error(transparent)]
    Http(#[from] Error),
    #[error("Spotify: {0}")]
    Spotify(#[from] SpotifyError),
}

pub struct CoverArtFinder {
    user_agent: String,
    musicbrainz: Throttle,
    itunes: Throttle,
    spotify: Option<SpotifyCatalog>,
}

impl CoverArtFinder {
    pub fn new(config: &CoverArt, spotify: &Spotify) -> Self {
        let interval = |polite: Duration| if config.throttle { polite } else { Duration::ZERO };

        Self {
            user_agent: config.user_agent(),
            musicbrainz: Throttle::every(interval(MUSICBRAINZ_INTERVAL)),
            itunes: Throttle::every(interval(ITUNES_INTERVAL)),
            spotify: SpotifyCatalog::new(spotify, interval(SPOTIFY_INTERVAL)),
        }
    }

    /// Find a release's front cover from the Cover Art Archive, then iTunes, then Spotify when it's configured.
    ///
    /// `Ok(None)` means every source answered and none had the release; an error means the answer is still unknown.
    /// While Spotify is rate limited that error is `SpotifyError::RateLimited`, raised without asking Spotify.
    pub async fn find(&mut self, artist: &str, release: &str) -> Result<Option<CoverImage>, LookupError> {
        if let Some(image) = self.search_cover_art_archive(artist, release).await? {
            return Ok(Some(image));
        }

        if let Some(image) = self.search_itunes(artist, release).await? {
            return Ok(Some(image));
        }

        self.search_spotify(artist, release).await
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

    async fn search_spotify(&mut self, artist: &str, release: &str) -> Result<Option<CoverImage>, LookupError> {
        let Some(catalog) = self.spotify.as_mut() else {
            return Ok(None);
        };

        let albums = catalog
            .search(&format!("{artist} {}", without_qualifiers(release)))
            .await?;
        let image_url = closest_match(&albums, artist, release)
            .and_then(SpotifyAlbum::preferred_image_url)
            .map(ToOwned::to_owned);
        let Some(image_url) = image_url else {
            return Ok(None);
        };

        Ok(self.download("spotify", &image_url).await?)
    }

    async fn download(&self, source: &'static str, url: &str) -> Result<Option<CoverImage>, Error> {
        download_image(source, url, &self.user_agent, 3, None).await
    }
}

/// Download a Spotify CDN cover, preferring its 300px variant when given a 640px URL.
pub(crate) async fn download_spotify_image(
    url: &str,
    user_agent: &str,
    attempts: u32,
    timeout: Option<Duration>,
) -> Result<Option<CoverImage>, Error> {
    if let Some(smaller) = spotify::spotify_300px_url(url)
        && let Ok(Some(image)) = download_image("spotify", &smaller, user_agent, 1, timeout).await
    {
        return Ok(Some(image));
    }

    download_image("spotify", url, user_agent, attempts, timeout).await
}

async fn download_image(
    source: &'static str,
    url: &str,
    user_agent: &str,
    attempts: u32,
    timeout: Option<Duration>,
) -> Result<Option<CoverImage>, Error> {
    let mut request = client::get(url).header("user-agent", user_agent).ensure_successful();

    if let Some(timeout) = timeout {
        request = request.timeout(timeout);
    }

    if attempts > 1 {
        request = request
            .retry(attempts, Backoff::exponential(1.seconds()))
            .retry_when(|error, _attempt| !is_not_found(error));
    }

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

/// Spotify's public catalogue, read with an app-only token that is fetched once and reused until it expires.
pub(crate) struct SpotifyCatalog {
    config: Spotify,
    token: Option<(String, Instant)>,
    throttle: Throttle,
    rate_limited_until: Option<Instant>,
    /// The UTC day whose request budget is spent.
    budget_spent_on: Option<String>,
}

impl SpotifyCatalog {
    /// `None` when the app has no Spotify credentials.
    pub(crate) fn new(config: &Spotify, interval: Duration) -> Option<Self> {
        config.is_configured().then(|| Self {
            config: config.clone(),
            token: None,
            throttle: Throttle::every(interval),
            rate_limited_until: None,
            budget_spent_on: None,
        })
    }

    pub(crate) async fn tracks(&mut self, album_id: &str) -> Result<Vec<SpotifyAlbumTrack>, SpotifyError> {
        let token = self.ready().await?;
        let result = spotify::album_tracks(&token, album_id).await;

        self.note(result).await
    }

    pub(crate) async fn search(&mut self, query: &str) -> Result<Vec<SpotifyAlbum>, SpotifyError> {
        let token = self.ready().await?;
        let result = spotify::search_albums(&token, query).await;

        self.note(result).await
    }

    /// A token for the next request, or `RateLimited` without asking Spotify while a lockout is being waited out or
    /// the day's request budget is spent.
    async fn ready(&mut self) -> Result<String, SpotifyError> {
        if self.is_paused().await || !self.spend_budget().await {
            return Err(SpotifyError::RateLimited { retry_after: None });
        }

        self.throttle.wait().await;
        let token = self.token().await;

        self.note(token).await
    }

    async fn is_paused(&self) -> bool {
        self.rate_limited_until.is_some_and(|until| Instant::now() < until)
            || cache::has(SPOTIFY_RATE_LIMIT_KEY).await.unwrap_or(false)
    }

    /// Count one request against today's budget, or say that none is left.
    async fn spend_budget(&mut self) -> bool {
        let today = laravel::now().strftime("%Y-%m-%d").to_string();
        if self.budget_spent_on.as_deref() == Some(today.as_str()) {
            return false;
        }

        let key = format!("{SPOTIFY_DAILY_COUNT_KEY}:{today}");
        // A cache that cannot count must not stop lookups, so an error spends nothing.
        let used = cache::increment_or_add(&key, 1, 25.hours()).await.unwrap_or(0);
        if used > self.config.catalog_daily_limit {
            tracing::warn!(
                limit = self.config.catalog_daily_limit,
                "Spotify catalogue budget for today is spent"
            );
            self.budget_spent_on = Some(today);
            return false;
        }

        true
    }

    async fn note<T>(&mut self, result: Result<T, SpotifyError>) -> Result<T, SpotifyError> {
        match &result {
            Err(SpotifyError::Unauthorized) => self.token = None,
            Err(SpotifyError::RateLimited { retry_after }) => {
                let pause = retry_after
                    .map_or(SPOTIFY_DEFAULT_PAUSE, |wait| wait + SPOTIFY_PAUSE_MARGIN)
                    .min(SPOTIFY_LONGEST_PAUSE);
                tracing::warn!(
                    seconds = pause.as_secs(),
                    "Spotify rate limit reached; pausing catalogue lookups"
                );

                self.rate_limited_until = Some(Instant::now() + pause);
                if let Err(error) = cache::put(SPOTIFY_RATE_LIMIT_KEY, true, pause).await {
                    tracing::warn!(error = %error, "failed remembering the Spotify rate limit");
                }
            }
            _ => {}
        }

        result
    }

    async fn token(&mut self) -> Result<String, SpotifyError> {
        if let Some((token, renew_at)) = &self.token
            && Instant::now() < *renew_at
        {
            return Ok(token.clone());
        }

        let response = spotify::client_credentials_token(&self.config).await?;
        // Renew a minute early so a token never lapses between being handed out and being used...
        let lifetime = Duration::from_secs(response.expires_in.max(0) as u64).saturating_sub(Duration::from_secs(60));
        self.token = Some((response.access_token.clone(), Instant::now() + lifetime));

        Ok(response.access_token)
    }
}

pub(crate) struct Throttle {
    interval: Duration,
    last_request: Option<Instant>,
}

impl Throttle {
    pub(crate) fn every(interval: Duration) -> Self {
        Self {
            interval,
            last_request: None,
        }
    }

    pub(crate) async fn wait(&mut self) {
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
pub(crate) struct ArtistCredit {
    name: String,
    joinphrase: Option<String>,
}

/// Scrobbles usually carry only the lead artist, so accept either the full credit or its first name.
pub(crate) fn credited_names(credits: &[ArtistCredit]) -> Vec<String> {
    let full_credit = credits
        .iter()
        .map(|credit| format!("{}{}", credit.name, credit.joinphrase.as_deref().unwrap_or_default()))
        .collect();

    credits
        .first()
        .map(|lead| lead.name.clone())
        .into_iter()
        .chain([full_credit])
        .collect()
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

pub(crate) trait Candidate {
    fn artists(&self) -> Vec<String>;
    fn title(&self) -> &str;
}

impl Candidate for ReleaseGroup {
    fn artists(&self) -> Vec<String> {
        credited_names(&self.artist_credit)
    }

    fn title(&self) -> &str {
        &self.title
    }
}

impl Candidate for SpotifyAlbum {
    fn artists(&self) -> Vec<String> {
        self.artists.iter().map(|artist| artist.name.clone()).collect()
    }

    fn title(&self) -> &str {
        &self.name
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
pub(crate) fn closest_match<'a, C: Candidate>(candidates: &'a [C], artist: &str, release: &str) -> Option<&'a C> {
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
pub(crate) fn comparable(text: &str) -> String {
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
pub(crate) fn without_qualifiers(title: &str) -> String {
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

pub(crate) fn lucene_phrase(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

fn is_not_found(error: &Error) -> bool {
    matches!(error, Error::Status(response) if response.status() == 404)
}

pub fn image_extension(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0xFF, 0xD8, 0xFF, ..] => Some("jpg"),
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [b'G', b'I', b'F', b'8', ..] => Some("gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        _ => None,
    }
}
