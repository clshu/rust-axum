use axum::extract::FromRef;

use crate::model::ModelController;

pub use self::error::{Error, Result};

mod error;
pub mod mw_auth;
pub mod mw_response;
pub mod routes_login;
pub mod routes_static;
pub mod routes_ticket;
pub mod routes_user;

// #[derive(Clone, FromRef)]
// pub struct AppState {
//     mc: ModelController,
// }
