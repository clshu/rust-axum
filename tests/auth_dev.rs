#[allow(dead_code)] // Not every shared helper is used here.
mod common;

use anyhow::{Context, Result, ensure};
use common::{AuthClient, TestUser};

#[tokio::test]
async fn auth_dev() -> Result<()> {
    let users = [TestUser::new("auth_dev", "welcome_auth_dev")?];

    common::run_with_users(&users, run_auth_tests, async |_| Ok(())).await
}

async fn run_auth_tests(hc: &AuthClient, users: &[TestUser]) -> Result<()> {
    // -- Login returns the JWT in the body, and sets no cookie.
    let anon = AuthClient::anonymous()?;
    let token = common::login(&anon, &users[0]).await?;
    ensure!(
        token.split('.').count() == 3,
        "token should be a JWT: {token}"
    );
    ensure!(
        anon.cookie("auth-token").is_none(),
        "login must not set a cookie"
    );

    // -- A request with the Bearer token succeeds.
    let res = hc.do_get("/api/users").await?;
    hc.print(&res).await?;
    ensure!(
        res.status().is_success(),
        "request with a valid token should succeed: {}",
        res.status()
    );

    // -- No Authorization header is 401.
    let res = anon.do_get("/api/users").await?;
    ensure!(
        res.status() == 401,
        "request without a token should be 401: {}",
        res.status()
    );

    // -- Bad formats are 401.
    let (head, _) = token.rsplit_once('.').context("token without signature")?;
    for authorization in [
        format!("Basic {token}"),
        token.clone(),
        "Bearer not-a-jwt".to_string(),
        "Bearer aaa.bbb.ccc".to_string(),
        // Valid header and payload, forged signature.
        format!("Bearer {head}.forged"),
    ] {
        let status = get_users_with(&authorization).await?;
        ensure!(
            status == 401,
            "Authorization {authorization:?} should be 401: {status}"
        );
    }

    Ok(())
}

/// GET /api/users with `authorization` as the `Authorization` header, from a fresh client.
async fn get_users_with(authorization: &str) -> Result<u16> {
    let client = AuthClient::with_header(authorization)?;
    let res = client.do_get("/api/users").await?;
    client.print(&res).await?;
    Ok(res.status().as_u16())
}
