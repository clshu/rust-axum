use crate::model::ModelController;
use crate::util::{password, session};
use crate::web::AUTH_TOKEN;
use crate::{Error, Result};
use axum::extract::State;
use axum::{Json, Router, routing::post};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tower_cookies::Cookies;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
struct LoginPayload {
    username: String,
    password: String,
}

/// The session token is only in the HttpOnly cookie, never in the body,
/// so JavaScript can't read it.
#[derive(Debug, Serialize)]
struct LoginReturn {
    id: Uuid,
    username: String,
}

pub fn routes(mc: ModelController) -> Router {
    Router::new()
        .route("/api/login", post(api_login))
        .route("/api/logout", post(api_logout))
        .with_state(mc)
}

async fn api_login(
    State(mc): State<ModelController>,
    cookies: Cookies,
    Json(payload): Json<LoginPayload>,
) -> Result<Json<LoginReturn>> {
    println!("->> {:<12} - api_login", "HANDLER");

    // -- Find the user. Unknown username and wrong password both yield LoginFail,
    //    so the response doesn't reveal which usernames exist.
    let user = mc
        .get_user_by_username(&payload.username)
        .await
        .map_err(|_| Error::LoginFail)?;

    // -- Verify the password against the stored Argon2 hash.
    if !password::compare_password(&payload.password, &user.password) {
        return Err(Error::LoginFail);
    }

    // -- End the session the browser had before, if any: a login always gets a fresh token.
    if let Some(old) = cookies.get(AUTH_TOKEN) {
        mc.revoke_session(old.value()).await?;
    }

    // -- Create the session, and send its token in the cookie.
    let token = mc.create_session(user.id).await?;
    cookies.add(session::build_session_cookie(token, mc.cfg.session_ttl_secs));

    Ok(Json(LoginReturn {
        id: user.id,
        username: user.username,
    }))
}

/// Revoke the session and delete the cookie. Succeeds without a session too.
async fn api_logout(State(mc): State<ModelController>, cookies: Cookies) -> Result<Json<Value>> {
    println!("->> {:<12} - api_logout", "HANDLER");

    if let Some(cookie) = cookies.get(AUTH_TOKEN) {
        mc.revoke_session(cookie.value()).await?;
    }
    cookies.remove(session::removal_cookie());

    Ok(Json(json!({ "logged_out": true })))
}
