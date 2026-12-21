use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::{ApiToken, User};

#[singleton]
pub struct ApiTokens;

impl ApiTokens {
    pub fn extract_token(request: &Request) -> Option<&str> {
        if let Some(bearer) = request.bearer_token() {
            return Some(bearer);
        }

        let header = request.header("authorization")?;
        let (scheme, value) = header.split_once(' ')?;

        if scheme.eq_ignore_ascii_case("token") {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }

        None
    }

    pub async fn resolve_user(token: &str) -> laravel::Result<Option<User>> {
        let hash = ApiToken::hash_plaintext(token);

        let Some(mut api_token) = ApiToken::first_where(ApiToken::token_hash.eq(hash)).await? else {
            return Ok(None);
        };

        let Some(user) = User::find(api_token.user_id).await? else {
            return Ok(None);
        };

        let now = laravel::now().timestamp();
        let should_touch = api_token.last_used_at.is_none_or(|last| last.plus(5.minutes()) <= now);

        if should_touch {
            let _ = update!(api_token {
                last_used_at: Some(now)
            })
            .await;
        }

        Ok(Some(user))
    }
}

impl RequestGuard for ApiTokens {
    type User = User;

    async fn user(&self, request: &mut Request) -> laravel::Result<Option<User>> {
        let Some(token) = Self::extract_token(request) else {
            return Ok(None);
        };

        Self::resolve_user(token).await
    }
}
