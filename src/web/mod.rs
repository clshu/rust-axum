use axum::extract::FromRef;

use crate::model::ModelController;

pub mod mw_auth;
pub mod routes_login;
pub mod routes_ticket;
pub mod routes_user;

// #[derive(Clone, FromRef)]
// pub struct AppState {
//     mc: ModelController,
// }
