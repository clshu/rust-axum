use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug)]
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
        println!("->> {:12} - {self:?}", "INTO_RES");

        match self {
            Error::LoginFail
            | Error::AuthFailNoAuthHeader
            | Error::AuthTokenInvalidFormat
            | Error::AuthTokenExpired
            | Error::AuthFailCtxNotInRequestExt => (StatusCode::UNAUTHORIZED, "UNAUTHORIZED").into_response(),
            _ => (StatusCode::INTERNAL_SERVER_ERROR, "UNHANDLER_CLIENT_ERROR").into_response(),
        }
    }
}
// region:    --- Error Boilerplate

impl core::fmt::Display for Error {
    fn fmt(&self, fmt: &mut core::fmt::Formatter) -> core::result::Result<(), core::fmt::Error> {
        write!(fmt, "{self:?}")
    }
}

impl std::error::Error for Error {}

// endregion: --- Error Boilerplate
