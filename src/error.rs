use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use tracing::debug;

use crate::{model, web};

pub type Result<T> = core::result::Result<T, Error>;

/// App-level error: wraps the error of each layer as its source.
/// `?` converts `model::Error` and `web::Error` into it (see the `From` impls).
#[derive(Debug, Clone, Serialize)]
// Untagged: serializes as the inner error (`{"type": ..., "data": ...}`),
// so the request log line keeps the same shape.
#[serde(untagged)]
pub enum Error {
    Model(model::Error),
    Web(web::Error),
}

// region:    --- Froms

impl From<model::Error> for Error {
    fn from(val: model::Error) -> Self {
        Self::Model(val)
    }
}

impl From<web::Error> for Error {
    fn from(val: web::Error) -> Self {
        Self::Web(val)
    }
}

// endregion: --- Froms

/// The variant name of the inner error (e.g. `"LoginFail"`), used as the log's `error_type`.
impl AsRef<str> for Error {
    fn as_ref(&self) -> &str {
        match self {
            Self::Model(e) => e.as_ref(),
            Self::Web(e) => e.as_ref(),
        }
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        debug!("->> {:12} - {self:?}", "INTO_RES");

        // Create a placeholder for Axum response
        let mut response = StatusCode::INTERNAL_SERVER_ERROR.into_response();

        // Insert the Error into response
        response.extensions_mut().insert(self);

        response
    }
}

impl Error {
    pub fn client_status_and_error(&self) -> (StatusCode, ClientError) {
        use model::Error as M;
        use web::Error as W;

        match self {
            // -- Login
            Self::Web(W::LoginFail) => (StatusCode::UNAUTHORIZED, ClientError::LOGIN_FAIL),

            // -- Auth
            Self::Web(
                W::AuthFailNoAuthHeader
                | W::AuthTokenInvalidFormat
                | W::AuthTokenExpired
                | W::AuthFailCtxNotInRequestExt,
            ) => (StatusCode::UNAUTHORIZED, ClientError::NO_AUTH),

            // -- Model
            Self::Model(M::NotFound { .. }) => (StatusCode::NOT_FOUND, ClientError::NOT_FOUND),
            Self::Model(M::UserAlreadyExists { .. }) => {
                (StatusCode::CONFLICT, ClientError::USER_ALREADY_EXISTS)
            }
            Self::Model(M::UserGetByUsernameFail { .. }) => {
                (StatusCode::BAD_REQUEST, ClientError::INVALID_PARAMS)
            }

            // -- Fallback
            _ => (
                StatusCode::INTERNAL_SERVER_ERROR,
                ClientError::SERVICE_ERROR,
            ),
        }
    }
}

#[derive(Debug, strum_macros::AsRefStr)]
#[allow(non_camel_case_types)]
pub enum ClientError {
    LOGIN_FAIL,
    NO_AUTH,
    INVALID_PARAMS,
    SERVICE_ERROR,
    NOT_FOUND,
    USER_ALREADY_EXISTS,
}

// region:    --- Error Boilerplate

impl core::fmt::Display for Error {
    fn fmt(&self, fmt: &mut core::fmt::Formatter) -> core::result::Result<(), core::fmt::Error> {
        write!(fmt, "{self:?}")
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Model(e) => Some(e),
            Self::Web(e) => Some(e),
        }
    }
}

// endregion: --- Error Boilerplate

// region:    --- Tests
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{model, web};

    #[test]
    fn test_client_status_and_error() {
        let id = || "some-id".to_string();
        let msg = || "internal detail".to_string();
        let cases: Vec<(Error, StatusCode, &str)> = vec![
            // -- Login
            (
                web::Error::LoginFail.into(),
                StatusCode::UNAUTHORIZED,
                "LOGIN_FAIL",
            ),
            // -- Auth
            (
                web::Error::AuthFailNoAuthHeader.into(),
                StatusCode::UNAUTHORIZED,
                "NO_AUTH",
            ),
            (
                web::Error::AuthTokenInvalidFormat.into(),
                StatusCode::UNAUTHORIZED,
                "NO_AUTH",
            ),
            (
                web::Error::AuthTokenExpired.into(),
                StatusCode::UNAUTHORIZED,
                "NO_AUTH",
            ),
            (
                web::Error::AuthFailCtxNotInRequestExt.into(),
                StatusCode::UNAUTHORIZED,
                "NO_AUTH",
            ),
            // -- Model
            (
                model::Error::NotFound { id: id() }.into(),
                StatusCode::NOT_FOUND,
                "NOT_FOUND",
            ),
            (
                model::Error::UserAlreadyExists { username: id() }.into(),
                StatusCode::CONFLICT,
                "USER_ALREADY_EXISTS",
            ),
            (
                model::Error::UserGetByUsernameFail {
                    username: id(),
                    msg: msg(),
                }
                .into(),
                StatusCode::BAD_REQUEST,
                "INVALID_PARAMS",
            ),
            // -- Fallback: everything else is a 500, without the details.
            (
                web::Error::TokenGenerateFail { msg: msg() }.into(),
                StatusCode::INTERNAL_SERVER_ERROR,
                "SERVICE_ERROR",
            ),
            (
                model::Error::TicketCreateFail { msg: msg() }.into(),
                StatusCode::INTERNAL_SERVER_ERROR,
                "SERVICE_ERROR",
            ),
            (
                model::Error::UserCreateFail { msg: msg() }.into(),
                StatusCode::INTERNAL_SERVER_ERROR,
                "SERVICE_ERROR",
            ),
        ];

        for (error, expected_status, expected_client_error) in cases {
            let (status, client_error) = error.client_status_and_error();
            assert_eq!(status, expected_status, "status of {error:?}");
            assert_eq!(
                client_error.as_ref(),
                expected_client_error,
                "client error of {error:?}"
            );
        }
    }
}
// endregion: --- Tests
