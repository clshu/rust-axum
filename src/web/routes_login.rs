use crate::Result;
use crate::model::ModelController;
use crate::util::{jwt, password};
use crate::web::Error;
use axum::extract::State;
use axum::{Json, Router, routing::post};
use serde::{Deserialize, Serialize};
use tracing::debug;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
struct LoginPayload {
    username: String,
    password: String,
}

/// `token` is the JWT the client sends back as `Authorization: Bearer <token>`.
#[derive(Debug, Serialize)]
struct LoginReturn {
    id: Uuid,
    username: String,
    token: String,
}

pub fn routes(mc: ModelController) -> Router {
    Router::new()
        .route("/api/login", post(api_login))
        .with_state(mc)
}

async fn api_login(
    State(mc): State<ModelController>,
    Json(payload): Json<LoginPayload>,
) -> Result<Json<LoginReturn>> {
    debug!("->> {:<12} - api_login", "HANDLER");

    // -- Find the user. Unknown username and wrong password both yield LoginFail,
    //    so the response doesn't reveal which usernames exist.
    let user = mc
        .mm
        .user
        .get_by_username(&payload.username)
        .await
        .map_err(|_| Error::LoginFail)?;

    // -- Verify the password against the stored Argon2 hash.
    if !password::compare_password(&payload.password, &user.password) {
        return Err(Error::LoginFail.into());
    }

    // -- Issue the JWT. Its `exp` claim (now + `JWT_TTL_SECS`) ends the session.
    let token = jwt::generate_token(&mc.cfg, &user.id.to_string())
        .map_err(|e| Error::TokenGenerateFail { msg: e.to_string() })?;

    Ok(Json(LoginReturn {
        id: user.id,
        username: user.username,
        token,
    }))
}
