use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use tracing::debug;
use uuid::Uuid;

use crate::error::Result;
use crate::model::ModelController;
use crate::model::user::{UserForCreate, UserRecord};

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
) -> Result<Json<UserRecord>> {
    debug!("->> {:<12} - create_user", "HANDLER");

    let user = mc.mm.user.create(&uc).await?;

    Ok(Json(user))
}

pub async fn get_user_by_id(
    State(mc): State<ModelController>,
    Path(id): Path<Uuid>,
) -> Result<Json<UserRecord>> {
    debug!("->> {:<12} - get_user_by_id", "HANDLER");

    let user = mc.mm.user.get_by_id(id).await?;

    Ok(Json(user))
}

pub async fn list_users(State(mc): State<ModelController>) -> Result<Json<Vec<UserRecord>>> {
    debug!("->> {:<12} - list_users", "HANDLER");

    let users = mc.mm.user.list().await?;

    Ok(Json(users))
}

pub async fn delete_user(
    State(mc): State<ModelController>,
    Path(id): Path<Uuid>,
) -> Result<Json<UserRecord>> {
    debug!("->> {:<12} - delete_user", "HANDLER");

    let user = mc.mm.user.delete(id).await?;

    Ok(Json(user))
}
