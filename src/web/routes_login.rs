use crate::model::ModelController;
use crate::util::{jwt, password};
use crate::{Error, Result, web};
use axum::extract::State;
use axum::{Json, Router, routing::post};
use serde::{Deserialize, Serialize};
use tower_cookies::{Cookie, Cookies};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
struct LoginPayload {
    username: String,
    password: String,
}

#[derive(Debug, Serialize)]
struct LoginReturn {
    id: Uuid,
    username: String,
    jwt_token: String,
}

pub fn routes(mc: ModelController) -> Router {
    Router::new()
        .route("/api/login", post(api_login))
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

    // -- Issue the JWT.
    let jwt_token = jwt::generate_token(&mc.cfg, &user.id.to_string(), mc.cfg.jwt_ttl_secs)
        .map_err(|e| Error::TokenGenerateFail { msg: e.to_string() })?;

    cookies.add(Cookie::new(web::AUTH_TOKEN, jwt_token.clone()));

    Ok(Json(LoginReturn {
        id: user.id,
        username: user.username,
        jwt_token,
    }))
}
