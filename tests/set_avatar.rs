use app::models::User;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];
const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F'];

fn temp_file(name: &str, bytes: &[u8]) -> String {
    let path = std::env::temp_dir().join(format!("rewind-test-{}-{name}", laravel::str::random(8)));
    std::fs::write(&path, bytes).unwrap();

    path.to_string_lossy().into_owned()
}

#[laravel::test]
async fn set_avatar_stores_the_image_and_shows_it_on_the_public_profile(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    create!(User::factory() { username: "aaron", public_profile: true }).await?;

    app.command(&format!("rewind:set-avatar AARON {}", temp_file("a.png", PNG)))
        .await
        .assert_successful();

    let first = User::query().sole().await?.avatar_path.expect("avatar path saved");
    assert!(
        first.starts_with("avatars/aaron-") && first.ends_with(".png"),
        "{first}"
    );
    disk.assert_contents(&first, PNG).await;

    app.get("/user/aaron")
        .await
        .assert_ok()
        .assert_inertia()
        .has("profile.avatar_url");

    // A new picture gets a new URL and replaces the old file.
    app.command(&format!("rewind:set-avatar aaron {}", temp_file("b.jpg", JPEG)))
        .await
        .assert_successful();

    let second = User::query().sole().await?.avatar_path.expect("avatar path saved");
    assert!(second.ends_with(".jpg") && second != first, "{second}");
    disk.assert_contents(&second, JPEG).await;
    disk.assert_missing(&first).await;

    Ok(())
}

#[laravel::test]
async fn set_avatar_rejects_files_that_are_not_images_and_unknown_users(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    create!(User::factory() { username: "aaron" }).await?;

    app.command(&format!(
        "rewind:set-avatar aaron {}",
        temp_file("a.txt", b"not an image")
    ))
    .await
    .assert_exit_code(1)
    .assert_error_output_contains("not a JPEG, PNG, GIF, or WebP");
    app.command(&format!("rewind:set-avatar nobody {}", temp_file("b.png", PNG)))
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("No user named @nobody");

    assert_eq!(User::query().sole().await?.avatar_path, None);

    Ok(())
}
