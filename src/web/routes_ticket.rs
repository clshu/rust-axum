use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use tracing::debug;
use uuid::Uuid;

use crate::ctx::Ctx;
use crate::error::Result;
use crate::model::ModelController;
use crate::model::ticket::{TicketForCreate, TicketRecord};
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
    ctx: Ctx,
    Json(tc): Json<TicketForCreate>,
) -> Result<Json<TicketRecord>> {
    debug!(
        "->> {:<12} - create_ticket user_id:{:?}",
        "HANDLER",
        ctx.user_id()
    );

    let ticket = mc.mm.ticket.create(&tc).await?;

    Ok(Json(ticket))
}

pub async fn get_ticket_by_id(
    State(mc): State<ModelController>,
    Path(id): Path<Uuid>,
) -> Result<Json<TicketRecord>> {
    debug!("->> {:<12} - get_ticket_by_id", "HANDLER");

    let ticket = mc.mm.ticket.get_by_id(id).await?;

    Ok(Json(ticket))
}

pub async fn list_tickets(State(mc): State<ModelController>) -> Result<Json<Vec<TicketRecord>>> {
    debug!("->> {:<12} - list_tickets", "HANDLER");

    let tickets = mc.mm.ticket.list().await?;

    Ok(Json(tickets))
}

pub async fn delete_ticket(
    State(mc): State<ModelController>,
    Path(id): Path<Uuid>,
) -> Result<Json<TicketRecord>> {
    debug!("->> {:<12} - delete_ticket", "HANDLER");

    let ticket = mc.mm.ticket.delete(id).await?;

    Ok(Json(ticket))
}
