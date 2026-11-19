#![allow(unused)]

use anyhow::Result;
use serde_json::json;

const URL: &str = "http://localhost:8080";

#[tokio::test]
async fn quick_dev() -> Result<()> {
    let hc = httpc_test::new_client(URL)?;

    hc.do_get("/hello?name=Bobby").await?.print().await?;
    hc.do_get("/hello2/Jerry").await?.print().await?;
    hc.do_get("/dist").await?.print().await?;
    hc.do_get("/dist").await?.print().await?;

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
