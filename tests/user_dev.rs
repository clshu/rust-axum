mod common;

use anyhow::Result;
use common::TestUser;
use httpc_test::Client;
use serde_json::json;

#[tokio::test]
async fn user_dev() -> Result<()> {
    let users = [
        TestUser::new("user_aaa", "welcome_aaa")?,
        TestUser::new("user_bbb", "welcome_bbb")?,
        TestUser::new("user_ccc", "welcome_ccc")?,
    ];

    // Creates the 3 users, then logs in as the 1st one.
    // There is no other data to clean up, as the users are always deleted.
    common::run_with_users(&users, run_user_tests, async |_| Ok(())).await
}

async fn run_user_tests(hc: &Client, users: &[TestUser]) -> Result<()> {
    // -- Creating a duplicate username must fail (unique index on username).
    let res = hc
        .do_post(
            "/api/users",
            json!({ "username": users[0].username, "password": "another_password" }),
        )
        .await?;
    res.print().await?;
    assert!(
        !res.status().is_success(),
        "create with duplicate username should fail"
    );

    // -- List the users created by this test.
    let names: Vec<&str> = users.iter().map(|u| u.username.as_str()).collect();
    let ids = common::list_ids(hc, "/api/users", "username", &names).await?;
    assert_eq!(
        ids.len(),
        users.len(),
        "expected exactly one listed user per test username"
    );

    // -- Get by id, delete, and check the deletion.
    //    Not the logged-in users[0]: deleting a user deletes its sessions (ON DELETE CASCADE),
    //    so the next requests would be 401. `run_with_users` deletes it last.
    let other_ids = common::list_ids(hc, "/api/users", "username", &names[1..]).await?;
    common::check_get_and_delete(hc, "/api/users", &other_ids).await
}
