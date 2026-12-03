use laravel::console::{Console, command};
use laravel::model::update;
use laravel::storage;
use sha2::{Digest, Sha256};

use crate::models::User;
use crate::services::cover_art::image_extension;

const MAX_AVATAR_BYTES: usize = 2 * 1024 * 1024;

/// Set a user's profile picture from an image file (JPEG, PNG, GIF, or WebP up to 2 MB).
#[command("rewind:set-avatar")]
pub async fn set_avatar(
    /// Username of the account to update.
    username: String,
    /// Path to the image file.
    path: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(mut user) = User::first_where(User::username.eq(username.to_lowercase())).await? else {
        console.error(format!("No user named @{username}."));
        return Ok(1);
    };

    let bytes = match tokio::fs::read(&path).await {
        Ok(bytes) => bytes,
        Err(error) => {
            console.error(format!("Could not read {path}: {error}"));
            return Ok(1);
        }
    };

    if bytes.len() > MAX_AVATAR_BYTES {
        console.error("The image is larger than 2 MB.");
        return Ok(1);
    }

    let Some(extension) = image_extension(&bytes) else {
        console.error("That file is not a JPEG, PNG, GIF, or WebP image.");
        return Ok(1);
    };

    // The content hash gives every new picture a new URL, so browsers and Cloudflare never show a stale one...
    let digest = hex::encode(Sha256::digest(&bytes));
    let avatar_path = format!("avatars/{}-{}.{extension}", user.username, &digest[..12]);
    let disk = storage::disk("public")?;
    disk.put(&avatar_path, bytes.as_slice()).await?;

    let previous = user.avatar_path.clone();
    update!(user {
        avatar_path: Some(avatar_path.as_str()),
    })
    .await?;

    if let Some(previous) = previous.filter(|previous| *previous != avatar_path) {
        disk.delete(&previous).await?;
    }

    console.success(format!("Updated the profile picture for @{}.", user.username));

    Ok(0)
}
