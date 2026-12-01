#[allow(dead_code)] // Not every shared helper is used here.
mod common;

use std::path::Path;

use anyhow::{Context, Result, ensure};
use common::AuthClient;
use httpc_test::Response;
use reqwest::StatusCode;

/// The files the server should return, read from the repo for comparison.
fn repo_file(rel_path: &str) -> Result<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(rel_path);
    std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))
}

#[tokio::test]
async fn static_dev() -> Result<()> {
    let hc = AuthClient::anonymous()?;
    let index_html = repo_file("web-folder/index.html")?;
    let page_404 = repo_file("web-errors/404.html")?;

    // -- `GET /` returns `web-folder/index.html`.
    let res = hc.do_get("/").await?;
    hc.print(&res).await?;
    check_html(&res, "/", StatusCode::OK, &index_html)?;

    // -- Paths with no handler and no file return the 404 page.
    //    `/404.html` included: the page lives outside the web folder, so it is not served as a file.
    for path in [
        "/nope",
        "/a/b/c",
        "/index.htm",
        "/404.html",
        "/api/does-not-exist",
    ] {
        let res = hc.do_get(path).await?;
        hc.print(&res).await?;
        check_html(&res, path, StatusCode::NOT_FOUND, &page_404)?;
    }

    Ok(())
}

/// `res` has `status`, an HTML content type, and exactly `body`.
fn check_html(res: &Response, path: &str, status: StatusCode, body: &str) -> Result<()> {
    ensure!(
        res.status() == status,
        "GET {path}: expected status {status}, got {}",
        res.status()
    );

    let content_type = res.header("content-type").unwrap_or_default();
    ensure!(
        content_type.starts_with("text/html"),
        "GET {path}: expected an HTML content type, got {content_type:?}"
    );

    ensure!(
        res.text_body()? == body,
        "GET {path}: body is not the expected HTML file"
    );

    Ok(())
}
