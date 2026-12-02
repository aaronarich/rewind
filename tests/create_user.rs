use app::console::create_user::{CreateUserError, create_user_account};
use laravel::testing::prelude::*;

#[laravel::test]
async fn create_user_account_validates_inputs_and_enforces_uniqueness(_app: Application) -> laravel::Result<()> {
    let created = create_user_account("  Aaron Rich  ", "Aaron_R", "Aaron@Example.COM", "correct-horse", true)
        .await
        .expect("valid user should be created");
    assert_eq!(created.name, "Aaron Rich");
    assert_eq!(created.username, "aaron_r");
    assert_eq!(created.email, "aaron@example.com");
    assert!(created.public_profile);

    let private_user = create_user_account("Private User", "private-1", "private@example.com", "secret-pass", false)
        .await
        .expect("private user should be created");
    assert!(!private_user.public_profile);

    // Empty and over-long names are rejected.
    assert!(matches!(
        create_user_account("   ", "validuser", "a@example.com", "password123", true).await,
        Err(CreateUserError::Invalid(_))
    ));
    let long_name = "N".repeat(256);
    assert!(matches!(
        create_user_account(&long_name, "validuser", "a@example.com", "password123", true).await,
        Err(CreateUserError::Invalid(_))
    ));

    // Invalid usernames are rejected.
    assert!(matches!(
        create_user_account("Valid", "x", "b@example.com", "password123", true).await,
        Err(CreateUserError::Invalid(_))
    ));
    assert!(matches!(
        create_user_account("Valid", "bad name!", "b@example.com", "password123", true).await,
        Err(CreateUserError::Invalid(_))
    ));

    // Invalid emails are rejected.
    for bad_email in [
        "not-an-email",
        "foo@",
        "@example.com",
        "foo@bar",
        "foo@bar.",
        "a b@example.com",
    ] {
        assert!(
            matches!(
                create_user_account("Valid", "validuser2", bad_email, "password123", true).await,
                Err(CreateUserError::Invalid(_))
            ),
            "expected `{bad_email}` to be rejected"
        );
    }

    // Short passwords are rejected.
    assert!(matches!(
        create_user_account("Valid", "validuser3", "c@example.com", "short", true).await,
        Err(CreateUserError::Invalid(_))
    ));

    // Duplicate username and duplicate email are rejected case-insensitively.
    assert!(matches!(
        create_user_account("Another", "AARON_R", "unique@example.com", "password123", true).await,
        Err(CreateUserError::DuplicateUsername(_))
    ));
    assert!(matches!(
        create_user_account("Another", "unique_user", "AARON@EXAMPLE.COM", "password123", true).await,
        Err(CreateUserError::DuplicateEmail(_))
    ));

    Ok(())
}
