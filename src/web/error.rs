use axum::response::{IntoResponse, Response};
use serde::Serialize;

pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug, Clone, Serialize, strum_macros::AsRefStr)]
#[serde(tag = "type", content = "data")]
pub enum Error {
    // -- Login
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
}

/// Web errors can be returned directly by middleware and extractors.
/// They go through the app-level `crate::Error`, so `mw_response_map` sees one error type.
impl IntoResponse for Error {
    fn into_response(self) -> Response {
        crate::Error::from(self).into_response()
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
