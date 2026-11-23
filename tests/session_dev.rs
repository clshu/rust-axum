#[allow(dead_code)] // Not every shared helper is used here.
mod common;

use anyhow::{Result, ensure};
use common::TestUser;
use httpc_test::Client;
use serde_json::json;

#[tokio::test]
async fn session_dev() -> Result<()> {
    let users = [TestUser::new("session_dev", "welcome_session_dev")?];

    // Logs in as the user; it is deleted afterwards (with a new login, as the test logs out).
    common::run_with_users(&users, run_session_tests, async |_| Ok(())).await
}

async fn run_session_tests(hc: &Client, users: &[TestUser]) -> Result<()> {
    // -- The token is only in the HttpOnly cookie, not in the login response.
    let user = &users[0];
    let res = hc
        .do_post(
            "/api/login",
            json!({ "username": user.username, "password": user.password }),
        )
        .await?;
    res.print().await?;
    ensure!(res.status().is_success(), "login should succeed");
    let body = res.json_body()?;
    ensure!(
        body.get("jwt_token").is_none() && body.get("token").is_none(),
        "login response must not contain the token: {body}"
    );
    let token = hc.cookie_value("auth-token").ok_or_else(|| anyhow::anyhow!("no auth cookie"))?;

    // -- A logged-in request succeeds.
    let res = hc.do_get("/api/users").await?;
    ensure!(res.status().is_success(), "request with a session should succeed");

    // -- After logout, the cookie is gone and requests are 401.
    let res = hc.do_post("/api/logout", json!({})).await?;
    res.print().await?;
    ensure!(res.status().is_success(), "logout should succeed");
    let res = hc.do_get("/api/users").await?;
    ensure!(res.status() == 401, "request after logout should be 401: {}", res.status());

    // -- The old token is revoked on the server: replaying it is 401 too.
    let status = get_users_with_token(&token).await?;
    ensure!(status == 401, "revoked token should be 401: {status}");

    // -- A made-up token is 401.
    let status = get_users_with_token("not-a-real-session").await?;
    ensure!(status == 401, "unknown token should be 401: {status}");

    Ok(())
}

/// GET /api/users with `token` set by hand as the auth cookie, from a fresh client.
async fn get_users_with_token(token: &str) -> Result<u16> {
    let client = httpc_test::new_client(common::URL)?;
    let res = client
        .reqwest_client()
        .get(format!("{}/api/users", common::URL))
        .header("Cookie", format!("auth-token={token}"))
        .send()
        .await?;

    Ok(res.status().as_u16())
}
