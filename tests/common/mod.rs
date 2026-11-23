//! Helpers shared by the integration tests.

use anyhow::{Context, Result, ensure};
use httpc_test::Client;
use serde_json::json;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::task::LocalSet;
use uuid::Uuid;

pub const URL: &str = "http://localhost:8080";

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

/// Create all `users`, login as the first one, run `test`.
/// Whether it passed or not, then run `cleanup` and delete the users that are left.
pub async fn run_with_users<T, C>(users: &[TestUser], test: T, cleanup: C) -> Result<()>
where
    T: AsyncFnOnce(&Client, &[TestUser]) -> Result<()> + 'static,
    C: AsyncFnOnce(&Client) -> Result<()>,
{
    let hc = Rc::new(httpc_test::new_client(URL)?);

    // -- Run in a separate task, so a failed assert can't skip the cleanup.
    //    It must be a local task, as the httpc_test futures are not `Send`.
    let local = LocalSet::new();
    let test_task = local.spawn_local({
        let (hc, users) = (hc.clone(), users.to_vec());
        async move {
            for user in &users {
                create_user(&hc, user).await?;
            }
            login(&hc, users.first().context("no test user to login with")?).await?;
            test(&hc, &users).await
        }
    });
    let test_result = local.run_until(test_task).await;

    // Without the cookie there was no login, so the test has created nothing to clean up.
    let data_result = match has_auth_cookie(&hc) {
        true => cleanup(&hc).await,
        false => Ok(()),
    };
    // The users go last, as `cleanup` needs the login.
    let users_result = delete_remaining_users(&hc, users).await;
    let cleanup_result = data_result.and(users_result);
    if let Err(e) = &cleanup_result {
        eprintln!("failed to clean up the test data: {e:#}");
    }

    // Report a test failure ahead of a cleanup failure.
    test_result??;
    cleanup_result
}

async fn create_user(hc: &Client, user: &TestUser) -> Result<()> {
    let TestUser { username, password } = user;
    let res = hc
        .do_post(
            "/api/users",
            json!({ "username": username, "password": password }),
        )
        .await?;
    res.print().await?;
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

/// Whether `hc` holds an unexpired auth cookie, i.e. will send one.
/// Not `hc.cookie(..)`: it also returns expired cookies, and a cookie deleted by the
/// server (logout, `Max-Age=0`) stays in the store as expired.
fn has_auth_cookie(hc: &Client) -> bool {
    hc.cookie_store()
        .lock()
        .unwrap()
        .iter_unexpired()
        .any(|c| c.name() == "auth-token")
}

/// Login as `user`. `hc` keeps the auth cookie for all later requests.
async fn login(hc: &Client, user: &TestUser) -> Result<()> {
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
    ensure!(
        res.res_cookie("auth-token").is_some(),
        "login should set the auth-token cookie"
    );

    Ok(())
}

async fn delete_remaining_users(hc: &Client, users: &[TestUser]) -> Result<()> {
    // Setup may have failed before the login, and cleanup needs the cookie.
    if !has_auth_cookie(hc)
        && let Some(user) = users.first()
    {
        login(hc, user).await?;
    }

    let names: Vec<&str> = users.iter().map(|u| u.username.as_str()).collect();
    delete_matching(hc, "/api/users", "username", &names).await
}

/// Delete the items at `path` whose `field` is one of `values`.
pub async fn delete_matching(
    hc: &Client,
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
    hc: &Client,
    path: &str,
    field: &str,
    values: &[impl AsRef<str>],
) -> Result<Vec<String>> {
    let res = hc.do_get(path).await?;
    res.print().await?;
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
pub async fn check_get_and_delete(hc: &Client, path: &str, ids: &[String]) -> Result<()> {
    let first_id = ids.first().context("no id to test with")?;
    let first_url = format!("{path}/{first_id}");

    let res = hc.do_get(&first_url).await?;
    res.print().await?;
    ensure!(res.status().is_success(), "get by id should succeed");
    ensure!(
        res.json_value::<String>("/id")? == *first_id,
        "get by id returned another id"
    );

    for id in ids {
        delete_by_id(hc, path, id).await?;
    }

    let res = hc.do_get(&first_url).await?;
    res.print().await?;
    ensure!(
        !res.status().is_success(),
        "get by id after delete should fail"
    );

    let res = hc.do_delete(&first_url).await?;
    res.print().await?;
    ensure!(
        !res.status().is_success(),
        "delete after delete should fail"
    );

    Ok(())
}

async fn delete_by_id(hc: &Client, path: &str, id: &str) -> Result<()> {
    let res = hc.do_delete(&format!("{path}/{id}")).await?;
    res.print().await?;
    ensure!(
        res.status().is_success(),
        "delete {path}/{id} failed: {}",
        res.status()
    );

    Ok(())
}
