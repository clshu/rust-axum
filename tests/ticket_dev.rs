mod common;

use anyhow::Result;
use common::TestUser;
use httpc_test::Client;
use serde_json::json;

#[tokio::test]
async fn ticket_dev() -> Result<()> {
    let users = [TestUser::new("ticket_dev", "welcome_ticket_dev")?];
    let titles = [
        common::unique_name("Ticket AAA")?,
        common::unique_name("Ticket BBB")?,
        common::unique_name("Ticket CCC")?,
    ];

    let test_titles = titles.clone();
    common::run_with_users(
        &users,
        async move |hc, _| run_ticket_tests(hc, &test_titles).await,
        async |hc| common::delete_matching(hc, "/api/tickets", "title", &titles).await,
    )
    .await
}

async fn run_ticket_tests(hc: &Client, titles: &[String]) -> Result<()> {
    // -- Create tickets.
    for title in titles {
        let res = hc
            .do_post("/api/tickets", json!({ "title": title }))
            .await?;
        res.print().await?;
        assert!(res.status().is_success(), "create {title} should succeed");
    }

    // -- List the tickets created by this test.
    let ids = common::list_ids(hc, "/api/tickets", "title", titles).await?;
    assert_eq!(
        ids.len(),
        titles.len(),
        "expected exactly one listed ticket per test title"
    );

    // -- Get by id, delete, and check the deletion.
    common::check_get_and_delete(hc, "/api/tickets", &ids).await
}
