use axum::Extension;
use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use uuid::Uuid;

use crate::error::Result;
use crate::model::ModelController;
use crate::model::ticket::{Ticket, TicketForCreate};
use crate::util::jwt::Claims;
// use crate::web::AppState;

pub fn routes(mc: ModelController) -> Router {
    // let app_state = AppState { mc };
    Router::new()
        .route("/tickets", post(create_ticket).get(list_tickets))
        .route("/tickets/{id}", get(get_ticket_by_id).delete(delete_ticket))
        .with_state(mc)
}

pub async fn create_ticket(
    State(mc): State<ModelController>,
    Extension(claims): Extension<Claims>,
    Json(tc): Json<TicketForCreate>,
) -> Result<Json<Ticket>> {
    println!("->> {:<12} - create_ticket id:{:?}", "HANDLER", claims.sub);

    let ticket = mc.create_ticket(&tc).await?;

    Ok(Json(ticket))
}

pub async fn get_ticket_by_id(
    State(mc): State<ModelController>,
    Path(id): Path<Uuid>,
) -> Result<Json<Ticket>> {
    println!("->> {:<12} - get_ticket_by_id", "HANDLER");

    let ticket = mc.get_ticket_by_id(id).await?;

    Ok(Json(ticket))
}

pub async fn list_tickets(State(mc): State<ModelController>) -> Result<Json<Vec<Ticket>>> {
    println!("->> {:<12} - list_tickets", "HANDLER");

    let tickets = mc.list_tickets().await?;

    Ok(Json(tickets))
}

pub async fn delete_ticket(
    State(mc): State<ModelController>,
    Path(id): Path<Uuid>,
) -> Result<Json<Ticket>> {
    println!("->> {:<12} - delete_ticket", "HANDLER");

    let ticket = mc.delete_ticket(id).await?;

    Ok(Json(ticket))
}
