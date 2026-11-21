#![allow(unused)]

use anyhow::Result;
use serde_json::json;

const URL: &str = "http://localhost:8080";

#[tokio::test]
async fn user_dev() -> Result<()> {
    let hc = httpc_test::new_client(URL)?;

    // -- Create users.
    for (username, password) in [
        ("user_aaa", "welcome_aaa"),
        ("user_bbb", "welcome_bbb"),
        ("user_ccc", "welcome_ccc"),
    ] {
        let res = hc
            .do_post(
                "/api/users",
                json!({
                    "username": username,
                    "password": password
                }),
            )
            .await?;
        res.print().await?;
        assert!(res.status().is_success(), "create {username} should succeed");
        assert_eq!(res.json_value::<String>("/username")?, username);

        // The password (or its hash) must never be returned.
        let body = res.json_body()?;
        assert!(
            body.get("password").is_none(),
            "response must not contain password: {body}"
        );
    }

    // -- Creating a duplicate username must fail (unique index on username).
    let res = hc
        .do_post(
            "/api/users",
            json!({
                "username": "user_aaa",
                "password": "another_password"
            }),
        )
        .await?;
    res.print().await?;
    assert!(
        !res.status().is_success(),
        "create with duplicate username should fail"
    );

    // -- List all users and keep the result.
    let res = hc.do_get("/api/users").await?;
    res.print().await?;
    let users = res.json_body()?;
    let users = users
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("GET /api/users did not return a JSON array"))?;
    assert!(!users.is_empty(), "expected at least one user");

    let ids: Vec<String> = users
        .iter()
        .map(|u| {
            u["id"]
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| anyhow::anyhow!("user without string id: {u}"))
        })
        .collect::<Result<_>>()?;

    // -- Get the first user by id.
    let first_id = &ids[0];
    let res = hc.do_get(&format!("/api/users/{first_id}")).await?;
    res.print().await?;
    assert!(res.status().is_success(), "get by id should succeed");
    assert_eq!(res.json_value::<String>("/id")?, *first_id);

    // -- Delete every user.
    for id in &ids {
        let res = hc.do_delete(&format!("/api/users/{id}")).await?;
        res.print().await?;
        assert!(res.status().is_success(), "delete {id} should succeed");
    }

    // -- The first user is gone: get by id and delete must both fail.
    let res = hc.do_get(&format!("/api/users/{first_id}")).await?;
    res.print().await?;
    assert!(
        !res.status().is_success(),
        "get by id after delete should fail"
    );

    let res = hc.do_delete(&format!("/api/users/{first_id}")).await?;
    res.print().await?;
    assert!(
        !res.status().is_success(),
        "delete after delete should fail"
    );

    // -- List all users again: should be an empty array.
    let res = hc.do_get("/api/users").await?;
    res.print().await?;
    assert!(res.status().is_success(), "list should succeed");
    let users = res.json_body()?;
    let users = users
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("GET /api/users did not return a JSON array"))?;
    assert!(
        users.is_empty(),
        "expected no users after deleting all, got {users:?}"
    );

    Ok(())
}
