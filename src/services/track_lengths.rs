use std::collections::HashMap;
use std::time::Duration;

use laravel::http::client::{self, Backoff, Error};
use laravel::prelude::*;
use serde::Deserialize;

use crate::config::services::{CoverArt, Spotify};
use crate::services::cover_art::{
    ArtistCredit, LookupError, MUSICBRAINZ_INTERVAL, SEARCH_ATTEMPTS, SPOTIFY_INTERVAL, SpotifyCatalog, Throttle,
    closest_match, comparable, credited_names, lucene_phrase, without_qualifiers,
};
use crate::services::spotify::SpotifyError;

const MUSICBRAINZ_RECORDING_URL: &str = "https://musicbrainz.org/ws/2/recording";

/// The lengths found for a release's tracks, keyed by the track names that were asked for.
#[derive(Debug, Default)]
pub struct TrackLengths {
    pub durations_ms: HashMap<String, i64>,
    /// The source that answered, or the first of them when both did.
    pub source: Option<&'static str>,
    /// Spotify was rate limited, so tracks still without a length may have one there.
    pub spotify_skipped: bool,
}

struct CatalogTrack {
    title: String,
    duration_ms: i64,
}

pub struct TrackLengthFinder {
    user_agent: String,
    musicbrainz: Throttle,
    spotify: Option<SpotifyCatalog>,
}

impl TrackLengthFinder {
    pub fn new(config: &CoverArt, spotify: &Spotify) -> Self {
        let interval = |polite: Duration| if config.throttle { polite } else { Duration::ZERO };

        Self {
            user_agent: config.user_agent(),
            musicbrainz: Throttle::every(interval(MUSICBRAINZ_INTERVAL)),
            spotify: SpotifyCatalog::new(spotify, interval(SPOTIFY_INTERVAL)),
        }
    }

    /// Find how long each of `tracks` runs on a release, from MusicBrainz and then, for any it didn't know, from
    /// Spotify when it's configured.
    pub async fn find(&mut self, artist: &str, release: &str, tracks: &[String]) -> Result<TrackLengths, LookupError> {
        let mut lengths = TrackLengths::default();

        let recordings = self.search_musicbrainz(artist, release).await?;
        lengths.add("musicbrainz", tracks, &recordings);

        if lengths.durations_ms.len() < tracks.len() {
            match self.search_spotify(artist, release).await {
                Ok(album) => lengths.add("spotify", tracks, &album),
                Err(LookupError::Spotify(SpotifyError::RateLimited { .. })) => lengths.spotify_skipped = true,
                Err(error) => return Err(error),
            }
        }

        Ok(lengths)
    }

    /// One search returns every recording on the release with its length, so an album costs a single request.
    async fn search_musicbrainz(&mut self, artist: &str, release: &str) -> Result<Vec<CatalogTrack>, Error> {
        let query = format!(
            "artist:\"{}\" AND release:\"{}\"",
            lucene_phrase(artist),
            lucene_phrase(&without_qualifiers(release))
        );

        self.musicbrainz.wait().await;
        let search: RecordingSearch = client::get(MUSICBRAINZ_RECORDING_URL)
            .header("user-agent", &self.user_agent)
            .accept_json()
            .query([("query", query.as_str()), ("fmt", "json"), ("limit", "100")])
            .retry(SEARCH_ATTEMPTS, Backoff::exponential(2.seconds()))
            .await?
            .json()?;

        let artist = comparable(artist);
        let exact = comparable(release);
        let loose = comparable(&without_qualifiers(release));

        // The search matches loosely, so keep only recordings by this artist that appear on this release.
        Ok(search
            .recordings
            .into_iter()
            .filter(|recording| {
                credited_names(&recording.artist_credit)
                    .iter()
                    .any(|name| comparable(name) == artist)
            })
            .filter(|recording| {
                recording
                    .releases
                    .iter()
                    .any(|on| comparable(&on.title) == exact || comparable(&without_qualifiers(&on.title)) == loose)
            })
            .filter_map(|recording| {
                Some(CatalogTrack {
                    title: recording.title,
                    duration_ms: recording.length.filter(|length| *length > 0)?,
                })
            })
            .collect())
    }

    async fn search_spotify(&mut self, artist: &str, release: &str) -> Result<Vec<CatalogTrack>, LookupError> {
        let Some(catalog) = self.spotify.as_mut() else {
            return Ok(Vec::new());
        };

        let albums = catalog
            .search(&format!("{artist} {}", without_qualifiers(release)))
            .await?;
        let Some(album_id) = closest_match(&albums, artist, release).and_then(|album| album.id.clone()) else {
            return Ok(Vec::new());
        };

        Ok(catalog
            .tracks(&album_id)
            .await?
            .into_iter()
            .filter_map(|track| {
                Some(CatalogTrack {
                    title: track.name,
                    duration_ms: track.duration_ms.filter(|duration| *duration > 0)?,
                })
            })
            .collect())
    }
}

impl TrackLengths {
    /// Match the wanted tracks still without a length against a source's track list: by exact title first, then
    /// ignoring qualifiers like "(Remastered)".
    fn add(&mut self, source: &'static str, wanted: &[String], catalog: &[CatalogTrack]) {
        let mut exact: HashMap<String, i64> = HashMap::new();
        let mut loose: HashMap<String, i64> = HashMap::new();

        // Results come best match first, so the first length seen for a title is the one to keep.
        for track in catalog {
            exact.entry(comparable(&track.title)).or_insert(track.duration_ms);
            loose
                .entry(comparable(&without_qualifiers(&track.title)))
                .or_insert(track.duration_ms);
        }

        for name in wanted {
            if self.durations_ms.contains_key(name) {
                continue;
            }

            let duration = exact
                .get(&comparable(name))
                .or_else(|| loose.get(&comparable(&without_qualifiers(name))));

            if let Some(duration) = duration {
                self.durations_ms.insert(name.clone(), *duration);
                self.source.get_or_insert(source);
            }
        }
    }
}

#[derive(Deserialize)]
struct RecordingSearch {
    #[serde(default)]
    recordings: Vec<Recording>,
}

#[derive(Deserialize)]
struct Recording {
    title: String,
    length: Option<i64>,
    #[serde(rename = "artist-credit", default)]
    artist_credit: Vec<ArtistCredit>,
    #[serde(default)]
    releases: Vec<RecordingRelease>,
}

#[derive(Deserialize)]
struct RecordingRelease {
    title: String,
}
