use tracing::debug;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;

pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug, Clone, Serialize, strum_macros::AsRefStr)]
#[serde(tag = "type", content = "data")]
pub enum Error {
    LoginFail,
    TokenGenerateFail {
        msg: String,
    },
    // -- Auth (JWT in the `Authorization: Bearer <token>` header) --
    AuthFailNoAuthHeader,
    /// Not `Bearer <token>`, or the token is not a well-formed JWT with a valid signature.
    AuthTokenInvalidFormat,
    AuthTokenExpired,
    /// A handler asked for a `Ctx`, but the auth middleware did not put one in the request.
    AuthFailCtxNotInRequestExt,

    // -- Model --
    /// The row with this id does not exist (`sqlx::Error::RowNotFound`).
    NotFound {
        id: String,
    },
    TicketCreateFail {
        msg: String,
    },
    TicketGetByIdFail {
        id: String,
        msg: String,
    },
    TicketListFail {
        msg: String,
    },
    TicketDeleteFail {
        id: String,
        msg: String,
    },

    UserPasswordHashFail {
        msg: String,
    },
    /// `username` is already taken (unique violation on insert).
    UserAlreadyExists {
        username: String,
    },
    UserCreateFail {
        msg: String,
    },
    UserGetByIdFail {
        id: String,
        msg: String,
    },
    UserGetByUsernameFail {
        username: String,
        msg: String,
    },
    UserListFail {
        msg: String,
    },
    UserDeleteFail {
        id: String,
        msg: String,
    },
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
        match self {
            // -- Login
            Self::LoginFail => (StatusCode::UNAUTHORIZED, ClientError::LOGIN_FAIL),

            // -- Auth
            Self::AuthFailNoAuthHeader
            | Self::AuthTokenInvalidFormat
            | Self::AuthTokenExpired
            | Self::AuthFailCtxNotInRequestExt => (StatusCode::UNAUTHORIZED, ClientError::NO_AUTH),

            // -- Model
            Self::NotFound { .. } => (StatusCode::NOT_FOUND, ClientError::NOT_FOUND),
            Self::UserAlreadyExists { .. } => {
                (StatusCode::CONFLICT, ClientError::USER_ALREADY_EXISTS)
            }
            Self::UserGetByUsernameFail { .. } => {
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

impl std::error::Error for Error {}

// endregion: --- Error Boilerplate
