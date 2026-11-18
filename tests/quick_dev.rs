#![allow(unused)]

use anyhow::Result;

const URL: &str = "http://localhost:8080";

#[tokio::test]
async fn quick_dev() -> Result<()> {
    let hc = httpc_test::new_client(URL)?;

    hc.do_get("/hello").await?.print().await?;
    hc.do_get("/hello2?name=Bobby").await?.print().await?;
    hc.do_get("/dist").await?.print().await?;

    Ok(())
}
