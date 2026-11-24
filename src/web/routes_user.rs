use tracing::debug;
use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use uuid::Uuid;

use crate::error::Result;
use crate::model::ModelController;
use crate::model::user::{User, UserForCreate};

pub fn routes(mc: ModelController) -> Router {
    Router::new()
        .route("/users", get(list_users))
        .route("/users/{id}", get(get_user_by_id).delete(delete_user))
        .with_state(mc)
}

pub fn routes_create_user(mc: ModelController) -> Router {
    Router::new()
        .route("/api/users", post(create_user))
        .with_state(mc)
}

pub async fn create_user(
    State(mc): State<ModelController>,
    Json(uc): Json<UserForCreate>,
) -> Result<Json<User>> {
    debug!("->> {:<12} - create_user", "HANDLER");

    let user = mc.create_user(&uc).await?;

    Ok(Json(user))
}

pub async fn get_user_by_id(
    State(mc): State<ModelController>,
    Path(id): Path<Uuid>,
) -> Result<Json<User>> {
    debug!("->> {:<12} - get_user_by_id", "HANDLER");

    let user = mc.get_user_by_id(id).await?;

    Ok(Json(user))
}

pub async fn list_users(State(mc): State<ModelController>) -> Result<Json<Vec<User>>> {
    debug!("->> {:<12} - list_users", "HANDLER");

    let users = mc.list_users().await?;

    Ok(Json(users))
}

pub async fn delete_user(
    State(mc): State<ModelController>,
    Path(id): Path<Uuid>,
) -> Result<Json<User>> {
    debug!("->> {:<12} - delete_user", "HANDLER");

    let user = mc.delete_user(id).await?;

    Ok(Json(user))
}
