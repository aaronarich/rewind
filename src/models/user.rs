use laravel::auth::{Authenticatable, RememberToken};
use laravel::hash::PasswordHash;
use laravel::model::{Faker, HasMany, HasOne, IntoCreate, create, factory, model};
use laravel::storage;
use laravel::str::Str;
use laravel::time::Timestamp;

use crate::models::{ApiToken, Listen, NowPlaying, SpotifyConnection};

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub username: String,
    #[default]
    pub public_profile: bool,
    pub avatar_path: Option<String>,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub api_tokens: HasMany<ApiToken>,
    #[has_many]
    pub listens: HasMany<Listen>,
    #[has_one]
    pub now_playing: HasOne<Option<NowPlaying>>,
    #[has_one]
    pub spotify_connection: HasOne<Option<SpotifyConnection>>,
}

impl User {
    pub async fn avatar_url(&self) -> laravel::Result<Option<String>> {
        match self.avatar_path.as_deref() {
            Some(path) => Ok(Some(storage::disk("public")?.url(path).await?)),
            None => Ok(None),
        }
    }

    /// Find a user whose profile is public; private and unknown usernames both fail with a 404.
    pub async fn find_public(username: &str) -> laravel::Result<Self> {
        Self::query()
            .filter(Self::username.eq(username.to_lowercase()) & Self::public_profile.eq(true))
            .first_or_fail()
            .await
    }

    /// Find a user whose listening a viewer may see: anyone's public profile, or the viewer's own private one.
    pub async fn find_visible_to(username: &str, viewer: Option<&Self>) -> laravel::Result<Self> {
        let username = username.to_lowercase();

        match viewer {
            Some(viewer) if viewer.username == username => Ok(viewer.clone()),
            _ => Self::find_public(&username).await,
        }
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        let email = fake.unique().email();
        let prefix = email.before("@").slug();
        let suffix = laravel::str::random(6).to_lowercase();

        create!(User {
            name: fake.name(),
            username: format!("{prefix}-{suffix}"),
            email,
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }

    pub fn private_profile(self) -> Self {
        self.state(|user, _| user.public_profile(false))
    }
}
