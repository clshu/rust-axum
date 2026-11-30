//! Helpers shared by the integration tests.
//!
//! The tests are self-contained: the first client a test creates starts the app
//! in the test process, on port 8081 (the dev server uses 8080),
//! connected to the test database (`DB_URL_TEST`).

use anyhow::{Context, Result, ensure};
use httpc_test::{Client, Response};
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue};
use serde_json::json;
use std::ops::Deref;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::task::LocalSet;
use uuid::Uuid;

pub const URL: &str = "http://127.0.0.1:8081";
const ADDR: &str = "127.0.0.1:8081";

/// Start the app once per test binary (each `tests/*.rs` file is its own process).
/// It runs on its own thread and runtime: each `#[tokio::test]` has its own runtime,
/// which stops when that test ends. The server stops when the process exits.
pub fn ensure_server() -> Result<()> {
    static STARTED: OnceLock<std::result::Result<(), String>> = OnceLock::new();

    STARTED
        .get_or_init(|| start_server().map_err(|e| format!("{e:#}")))
        .clone()
        .map_err(|e| anyhow::anyhow!("start the test server: {e}"))
}

fn start_server() -> Result<()> {
    rust_axum::config::load_env_files().map_err(|e| anyhow::anyhow!("load env files: {e}"))?;
    let cfg = rust_axum::config::build()
        .map_err(|e| anyhow::anyhow!("build config: {e}"))?
        .with_test_db();

    // The thread reports when the server is ready (bound and connected) or failed,
    // so no request goes out before. `block_on` can't run on the test's runtime thread.
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<()>>();
    std::thread::spawn(move || {
        let rt = match tokio::runtime::Runtime::new() {
            Ok(rt) => rt,
            Err(e) => return ready_tx.send(Err(e.into())).unwrap_or(()),
        };
        rt.block_on(async move {
            let setup = async {
                let listener = tokio::net::TcpListener::bind(ADDR)
                    .await
                    .with_context(|| format!("bind {ADDR} (is another test server running?)"))?;
                // Create the test database and tables, if needed.
                rust_axum::dev_db::init_test(&cfg.db_url).await?;
                let app = rust_axum::app(cfg).await?;
                anyhow::Ok((listener, app))
            };
            let (listener, app) = match setup.await {
                Ok(ok) => ok,
                Err(e) => return ready_tx.send(Err(e)).unwrap_or(()),
            };
            let _ = ready_tx.send(Ok(()));
            if let Err(e) = axum::serve(listener, app).await {
                eprintln!("test server failed: {e}");
            }
        })
    });

    ready_rx
        .recv()
        .context("the test server thread ended before it was ready")?
}

#[derive(Clone)]
pub struct TestUser {
    pub username: String,
    pub password: String,
}

impl TestUser {
    pub fn new(prefix: &str, password: &str) -> Result<Self> {
        Ok(Self {
            username: unique_name(prefix)?,
            password: password.to_string(),
        })
    }
}

/// `prefix` plus a timestamp and a random id, so each run only ever touches its own data.
/// The timestamp alone is not unique: the macOS clock only has microsecond resolution.
pub fn unique_name(prefix: &str) -> Result<String> {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();

    Ok(format!("{prefix}_{nanos}_{}", Uuid::new_v4().simple()))
}

/// Create all `users`, login as the first one, run `test` with a client that sends
/// the login's JWT as `Authorization: Bearer <token>`.
/// Whether it passed or not, then run `cleanup` and delete the users that are left.
pub async fn run_with_users<T, C>(users: &[TestUser], test: T, cleanup: C) -> Result<()>
where
    T: AsyncFnOnce(&AuthClient, &[TestUser]) -> Result<()> + 'static,
    C: AsyncFnOnce(&AuthClient) -> Result<()>,
{
    let hc = match setup(users).await {
        Ok(hc) => Rc::new(hc),
        // No login, so the test has created nothing but (some of) the users.
        Err(e) => {
            if let Err(ce) = delete_remaining_users(users).await {
                eprintln!("failed to clean up the test users: {ce:#}");
            }
            return Err(e);
        }
    };

    // -- Run in a separate task, so a failed assert can't skip the cleanup.
    //    It must be a local task, as the httpc_test futures are not `Send`.
    let local = LocalSet::new();
    let test_task = local.spawn_local({
        let (hc, users) = (hc.clone(), users.to_vec());
        async move { test(&hc, &users).await }
    });
    let test_result = local.run_until(test_task).await;

    let data_result = cleanup(&hc).await;
    // The users go last, as `cleanup` may need them.
    let users_result = delete_matching_users(&hc, users).await;
    let cleanup_result = data_result.and(users_result);
    if let Err(e) = &cleanup_result {
        eprintln!("failed to clean up the test data: {e:#}");
    }

    // Report a test failure ahead of a cleanup failure.
    test_result??;
    cleanup_result
}

/// Create all `users`, then login as the first one and return an authenticated client.
async fn setup(users: &[TestUser]) -> Result<AuthClient> {
    let hc = AuthClient::anonymous()?;
    for user in users {
        create_user(&hc, user).await?;
    }
    let token = login(&hc, users.first().context("no test user to login with")?).await?;

    AuthClient::bearer(&token)
}

/// An `httpc_test::Client` that remembers the `Authorization` header it sends with every
/// request (if any), so `print` can show it: `httpc_test` only prints the response.
/// Derefs to `Client`, so `do_get`, `do_post`, ... work as usual.
pub struct AuthClient {
    pub hc: Client,
    pub authorization: Option<String>,
}

impl AuthClient {
    /// A client without an `Authorization` header.
    pub fn anonymous() -> Result<Self> {
        ensure_server()?;
        Ok(Self {
            hc: httpc_test::new_client(URL)?,
            authorization: None,
        })
    }

    /// A client that sends `Authorization: Bearer <token>` with every request.
    pub fn bearer(token: &str) -> Result<Self> {
        Self::with_header(&format!("Bearer {token}"))
    }

    /// A client that sends `authorization` as the `Authorization` header with every request.
    pub fn with_header(authorization: &str) -> Result<Self> {
        ensure_server()?;
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, HeaderValue::from_str(authorization)?);
        let builder = reqwest::Client::builder().default_headers(headers);

        Ok(Self {
            hc: httpc_test::new_client_with_reqwest(URL, builder)?,
            authorization: Some(authorization.to_string()),
        })
    }

    /// `res.print()`, then the `Authorization` header that was sent for it.
    pub async fn print(&self, res: &Response) -> Result<()> {
        res.print().await?;
        if let Some(authorization) = &self.authorization {
            println!(
                "=> {:<15}:\n   Authorization: {authorization}\n",
                "Request Headers"
            );
        }
        Ok(())
    }
}

impl Deref for AuthClient {
    type Target = Client;

    fn deref(&self) -> &Client {
        &self.hc
    }
}

async fn create_user(hc: &AuthClient, user: &TestUser) -> Result<()> {
    let TestUser { username, password } = user;
    let res = hc
        .do_post(
            "/api/users",
            json!({ "username": username, "password": password }),
        )
        .await?;
    hc.print(&res).await?;
    ensure!(
        res.status().is_success(),
        "create {username} failed: {}",
        res.status()
    );
    ensure!(
        res.json_value::<String>("/username")? == *username,
        "create {username} returned another username"
    );

    // The password (or its hash) must never be returned.
    let body = res.json_body()?;
    ensure!(
        body.get("password").is_none(),
        "response must not contain password: {body}"
    );

    Ok(())
}

/// Login as `user`, and return the JWT of the response.
pub async fn login(hc: &AuthClient, user: &TestUser) -> Result<String> {
    let TestUser { username, password } = user;
    let res = hc
        .do_post(
            "/api/login",
            json!({ "username": username, "password": password }),
        )
        .await?;
    ensure!(
        res.status().is_success(),
        "login as {username} failed: {}",
        res.status()
    );

    res.json_value::<String>("/token")
        .context("login response should contain the token")
}

/// Login as the first of `users` (setup may have failed before the login), then delete them.
async fn delete_remaining_users(users: &[TestUser]) -> Result<()> {
    let Some(user) = users.first() else {
        return Ok(());
    };
    let token = login(&AuthClient::anonymous()?, user).await?;
    delete_matching_users(&AuthClient::bearer(&token)?, users).await
}

async fn delete_matching_users(hc: &AuthClient, users: &[TestUser]) -> Result<()> {
    let names: Vec<&str> = users.iter().map(|u| u.username.as_str()).collect();
    delete_matching(hc, "/api/users", "username", &names).await
}

/// Delete the items at `path` whose `field` is one of `values`.
pub async fn delete_matching(
    hc: &AuthClient,
    path: &str,
    field: &str,
    values: &[impl AsRef<str>],
) -> Result<()> {
    let mut result = Ok(());
    // Newest first, so the logged-in user is deleted last.
    for id in list_ids(hc, path, field, values).await?.iter().rev() {
        // Keep going on an error, to delete as much as possible.
        result = result.and(delete_by_id(hc, path, id).await);
    }

    result
}

/// Ids of the items at `path` whose `field` is one of `values` (the table may hold other entries).
pub async fn list_ids(
    hc: &AuthClient,
    path: &str,
    field: &str,
    values: &[impl AsRef<str>],
) -> Result<Vec<String>> {
    let res = hc.do_get(path).await?;
    hc.print(&res).await?;
    ensure!(
        res.status().is_success(),
        "GET {path} failed: {}",
        res.status()
    );

    let body = res.json_body()?;
    body.as_array()
        .with_context(|| format!("GET {path} did not return a JSON array"))?
        .iter()
        .filter(|item| {
            item[field]
                .as_str()
                .is_some_and(|v| values.iter().any(|value| value.as_ref() == v))
        })
        .map(|item| {
            item["id"]
                .as_str()
                .map(str::to_string)
                .with_context(|| format!("item without string id: {item}"))
        })
        .collect()
}

/// Get the first of `ids`, delete them all, then check that the first one is gone.
pub async fn check_get_and_delete(hc: &AuthClient, path: &str, ids: &[String]) -> Result<()> {
    let first_id = ids.first().context("no id to test with")?;
    let first_url = format!("{path}/{first_id}");

    let res = hc.do_get(&first_url).await?;
    hc.print(&res).await?;
    ensure!(res.status().is_success(), "get by id should succeed");
    ensure!(
        res.json_value::<String>("/id")? == *first_id,
        "get by id returned another id"
    );

    for id in ids {
        delete_by_id(hc, path, id).await?;
    }

    let res = hc.do_get(&first_url).await?;
    hc.print(&res).await?;
    ensure!(
        !res.status().is_success(),
        "get by id after delete should fail"
    );

    let res = hc.do_delete(&first_url).await?;
    hc.print(&res).await?;
    ensure!(
        !res.status().is_success(),
        "delete after delete should fail"
    );

    Ok(())
}

async fn delete_by_id(hc: &AuthClient, path: &str, id: &str) -> Result<()> {
    let res = hc.do_delete(&format!("{path}/{id}")).await?;
    hc.print(&res).await?;
    ensure!(
        res.status().is_success(),
        "delete {path}/{id} failed: {}",
        res.status()
    );

    Ok(())
}
