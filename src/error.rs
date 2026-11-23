use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    LoginFail,
    TokenGenerateFail { msg: String },
    AuthFailNoAuthTokenCookie,
    /// The cookie's token matches no session, or the session is expired or revoked.
    AuthFailInvalidSession,

    // -- Model --
    SessionCreateFail { msg: String },
    SessionGetFail { msg: String },
    SessionRevokeFail { msg: String },
    SessionDeleteFail { msg: String },

    TicketCreateFail { msg: String },
    TicketGetByIdFail { id: String, msg: String },
    TicketListFail { msg: String },
    TicketDeleteFail { id: String, msg: String },

    UserPasswordHashFail { msg: String },
    UserCreateFail { msg: String },
    UserGetByIdFail { id: String, msg: String },
    UserGetByUsernameFail { username: String, msg: String },
    UserListFail { msg: String },
    UserDeleteFail { id: String, msg: String },
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        println!("->> {:12} - {self:?}", "INTO_RES");

        match self {
            Error::LoginFail | Error::AuthFailNoAuthTokenCookie | Error::AuthFailInvalidSession => {
                (StatusCode::UNAUTHORIZED, "UNAUTHORIZED").into_response()
            }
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
