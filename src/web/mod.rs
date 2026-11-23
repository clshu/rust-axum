use axum::extract::FromRef;

use crate::model::ModelController;

pub mod mw_auth;
pub mod routes_login;
pub mod routes_ticket;
pub mod routes_user;

pub(crate) const AUTH_TOKEN: &str = "auth-token";

// #[derive(Clone, FromRef)]
// pub struct AppState {
//     mc: ModelController,
// }
