use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Rewind {
    #[env("ALLOW_REGISTRATION", default = false)]
    pub allow_registration: bool,
}

#[derive(Debug, Clone, Section)]
pub struct Spotify {
    #[env("SPOTIFY_CLIENT_ID")]
    pub client_id: Option<String>,
    #[env("SPOTIFY_CLIENT_SECRET")]
    pub client_secret: Option<String>,
    #[env("SPOTIFY_REDIRECT_URI")]
    pub redirect_uri: Option<String>,
    /// The most catalogue requests (album searches and track lists) the backfills may make in one UTC day.
    #[env("SPOTIFY_CATALOG_DAILY_LIMIT", default = 600)]
    pub catalog_daily_limit: i64,
    /// The pause before each request of a library upload, to stay clear of Spotify's unpublished rate limit.
    #[env("SPOTIFY_TRANSFER_INTERVAL_MS", default = 1000)]
    pub transfer_interval_ms: i64,
}

impl Spotify {
    pub fn is_configured(&self) -> bool {
        self.client_id.as_deref().is_some_and(|v| !v.is_empty())
            && self.client_secret.as_deref().is_some_and(|v| !v.is_empty())
    }

    pub fn redirect_uri(&self) -> String {
        self.redirect_uri
            .as_deref()
            .filter(|v| !v.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| {
                let config = laravel::config();
                let base = config.app.url.trim_end_matches('/');
                format!("{base}/connections/spotify/callback")
            })
    }
}

#[derive(Debug, Clone, Section)]
pub struct CoverArt {
    #[env("COVER_ART_CONTACT")]
    pub contact: Option<String>,
    #[env("COVER_ART_THROTTLE", default = true)]
    pub throttle: bool,
}

impl CoverArt {
    /// MusicBrainz asks API clients to name themselves, ideally with a contact URL or email.
    pub fn user_agent(&self) -> String {
        let app = concat!("Rewind/", env!("CARGO_PKG_VERSION"));

        match self
            .contact
            .as_deref()
            .map(str::trim)
            .filter(|contact| !contact.is_empty())
        {
            Some(contact) => format!("{app} ( {contact} )"),
            None => app.to_owned(),
        }
    }
}

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}
