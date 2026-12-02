use laravel::auth::policy;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::models::User;

#[model]
pub struct ApiToken {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    #[serde(skip)]
    pub token_hash: String,
    pub token_prefix: String,
    pub last_used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl ApiToken {
    pub fn hash_plaintext(token: &str) -> String {
        hex::encode(Sha256::digest(token.as_bytes()))
    }

    pub async fn generate_for(user: &User, name: impl Into<String>) -> laravel::Result<(Self, String)> {
        let plaintext = format!("rw_{}", laravel::str::random(40));
        let token_prefix: String = plaintext.chars().take(10).collect();
        let token_hash = Self::hash_plaintext(&plaintext);

        let token = create!(Self {
            user,
            name: name.into(),
            token_hash,
            token_prefix,
        })
        .await?;

        Ok((token, plaintext))
    }
}

pub struct ApiTokenPolicy;

#[policy]
impl ApiTokenPolicy {
    pub fn delete(user: &User, token: &ApiToken) -> bool {
        user.id == token.user_id
    }
}

#[factory(ApiToken)]
pub struct ApiTokenFactory;

impl ApiTokenFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<ApiToken> {
        let plaintext = format!("rw_{}", laravel::str::random(40));
        let token_prefix: String = plaintext.chars().take(10).collect();
        let token_hash = ApiToken::hash_plaintext(&plaintext);

        create!(ApiToken {
            user: User::factory(),
            name: "Scrobbler Token",
            token_hash,
            token_prefix,
        })
    }
}
