use axum::extract::FromRef;

use crate::model::ModelController;

pub mod routes_login;
pub mod routes_ticket;

const AUTH_TOKEN: &str = "auth-token";

// #[derive(Clone, FromRef)]
// pub struct AppState {
//     mc: ModelController,
// }
