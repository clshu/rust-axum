#![allow(unused)]

mod common;

use anyhow::Result;
use common::URL;
use serde_json::json;

#[tokio::test]
async fn quick_dev() -> Result<()> {
    common::ensure_server()?;
    let hc = httpc_test::new_client(URL)?;

    hc.do_get("/hello?name=Bobby").await?.print().await?;
    hc.do_get("/hello2/Jerry").await?.print().await?;
    // -- Static files from SERVICE_WEB_FOLDER (fallback service at `/`).
    // `/` serves `index.html`.
    hc.do_get("/").await?.print().await?;
    // Unknown path: returns `404.html` with status 404.
    hc.do_get("/some/unknown/path").await?.print().await?;

    let req_login = hc.do_post(
        "/api/login",
        json!({
            "username": "demo1",
            "password": "hello"
        }),
    );

    req_login.await?.print().await?;

    Ok(())
}
