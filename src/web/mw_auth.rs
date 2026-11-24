use axum::extract::{FromRequestParts, Request, State};
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum::middleware::Next;
use axum::response::Response;
use jsonwebtoken::errors::ErrorKind;
use uuid::Uuid;

use crate::ctx::Ctx;
use crate::model::ModelController;
use crate::util::jwt;
use crate::{Error, Result};

/// Require a valid, unexpired JWT in `Authorization: Bearer <token>` for every route
/// of the router it is layered on. On success, a `Ctx` built from the token's claims is put
/// in the request extensions, so handlers can take it as a `Ctx` argument (see the
/// `FromRequestParts` impl below).
pub async fn mw_require_auth(
    State(mc): State<ModelController>,
    mut req: Request,
    next: Next,
) -> Result<Response> {
    println!("->> {:<12} - mw_require_auth", "MIDDLEWARE");

    let header = req
        .headers()
        .get(AUTHORIZATION)
        .ok_or(Error::AuthFailNoAuthHeader)?
        .to_str()
        .map_err(|_| Error::AuthTokenInvalidFormat)?;

    let token = parse_bearer(header).ok_or(Error::AuthTokenInvalidFormat)?;

    // Checks the signature and the `exp` claim.
    let claims = jwt::validate_token(&mc.cfg, token).map_err(|e| match e.kind() {
        ErrorKind::ExpiredSignature => Error::AuthTokenExpired,
        _ => Error::AuthTokenInvalidFormat,
    })?;

    // The `sub` claim is the user id.
    let user_id = Uuid::parse_str(&claims.sub).map_err(|_| Error::AuthTokenInvalidFormat)?;

    let ctx = Ctx::new(user_id);
    req.extensions_mut().insert(ctx.clone());

    let mut res = next.run(req).await;
    // Also expose the Ctx on the response so outer layers (e.g. `main_response_mapper`,
    // which runs before this middleware has inserted it into the request) can log it.
    res.extensions_mut().insert(ctx);

    Ok(res)
}

// region:    --- Ctx Extractor
/// Lets handlers take `ctx: Ctx` as an argument. The `Ctx` is the one `mw_require_auth`
/// put in the request extensions; if it is missing (the route is not behind that
/// middleware), the request is rejected.
impl<S: Send + Sync> FromRequestParts<S> for Ctx {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self> {
        println!("->> {:<12} - Ctx", "EXTRACTOR");

        parts
            .extensions
            .get::<Ctx>()
            .cloned()
            .ok_or(Error::AuthFailCtxNotInRequestExt)
    }
}
// endregion: --- Ctx Extractor

/// The token of a `Bearer <token>` header value, if it has the JWT shape:
/// three non-empty, dot-separated base64url segments (header.payload.signature).
fn parse_bearer(header: &str) -> Option<&str> {
    let (scheme, token) = header.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("Bearer") {
        return None;
    }
    let token = token.trim();

    let segments: Vec<&str> = token.split('.').collect();
    let well_formed = segments.len() == 3
        && segments.iter().all(|s| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        });

    well_formed.then_some(token)
}

// region:    --- Tests
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_bearer_ok() {
        assert_eq!(parse_bearer("Bearer aaa.bbb.ccc"), Some("aaa.bbb.ccc"));
        assert_eq!(parse_bearer("bearer a-1.b_2.c3"), Some("a-1.b_2.c3"));
    }

    #[test]
    fn test_parse_bearer_bad_format() {
        for header in [
            "",
            "Bearer",
            "Bearer ",
            "Basic aaa.bbb.ccc",
            "aaa.bbb.ccc",
            "Bearer aaa.bbb",
            "Bearer aaa.bbb.ccc.ddd",
            "Bearer aaa..ccc",
            "Bearer aaa.b+b.ccc",
            "Bearer not-a-jwt",
        ] {
            assert_eq!(parse_bearer(header), None, "should reject {header:?}");
        }
    }
}
// endregion: --- Tests
