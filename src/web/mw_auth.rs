use axum::extract::{FromRequestParts, OptionalFromRequestParts, Request, State};
use axum::http::HeaderMap;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum::middleware::Next;
use axum::response::Response;
use jsonwebtoken::errors::ErrorKind;
use tracing::debug;
use uuid::Uuid;

use crate::ctx::Ctx;
use crate::model::ModelController;
use crate::util::jwt;
use crate::web::{Error, Result};

/// Resolve the caller's identity for every request (layered on the whole app).
/// It never rejects: the outcome, `Result<Ctx>`, is stored in the request extensions,
/// so public routes can ignore it and protected routes can report the exact failure.
pub async fn mw_ctx_resolver(
    State(mc): State<ModelController>,
    mut req: Request,
    next: Next,
) -> Response {
    debug!("->> {:<12} - mw_ctx_resolver", "MIDDLEWARE");

    let result_ctx = resolve_ctx(&mc, req.headers());
    req.extensions_mut().insert(result_ctx);

    next.run(req).await
}

/// Require an authenticated caller for every route of the router it is layered on.
/// The work is done by `mw_ctx_resolver`; this only rejects when it failed, with
/// the error it recorded (no header, bad format, expired, ...).
pub async fn mw_require_auth(ctx: Result<Ctx>, req: Request, next: Next) -> Result<Response> {
    debug!("->> {:<12} - mw_require_auth - {ctx:?}", "MIDDLEWARE");

    ctx?;

    Ok(next.run(req).await)
}

/// Build a `Ctx` from a valid, unexpired JWT in `Authorization: Bearer <token>`.
fn resolve_ctx(mc: &ModelController, headers: &HeaderMap) -> Result<Ctx> {
    let header = headers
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

    Ok(Ctx::new(user_id))
}

// region:    --- Ctx Extractor
/// Lets handlers take `ctx: Ctx` as an argument. It returns the `Ctx` that
/// `mw_ctx_resolver` resolved, or rejects with the error it recorded
/// (`AuthFailCtxNotInRequestExt` if the resolver did not run).
impl<S: Send + Sync> FromRequestParts<S> for Ctx {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self> {
        debug!("->> {:<12} - Ctx", "EXTRACTOR");

        parts
            .extensions
            .get::<Result<Ctx>>()
            .ok_or(Error::AuthFailCtxNotInRequestExt)?
            .clone()
    }
}

/// Lets handlers and layers take `ctx: Option<Ctx>`: `Some` for an authenticated
/// caller, `None` otherwise. Never rejects, so it suits public routes.
impl<S: Send + Sync> OptionalFromRequestParts<S> for Ctx {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Option<Self>> {
        Ok(parts
            .extensions
            .get::<Result<Ctx>>()
            .and_then(|r| r.as_ref().ok())
            .cloned())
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
    use crate::model::test_support::{mc_without_db, now_plus, test_config, token_with};
    use axum::http::HeaderValue;

    const SECRET: &str = "mw-auth-test-secret";

    fn bearer_headers(token: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        let value = HeaderValue::from_str(&format!("Bearer {token}")).expect("header value");
        headers.insert(AUTHORIZATION, value);
        headers
    }

    #[tokio::test]
    async fn test_resolve_ctx_valid_token() {
        let mc = mc_without_db(test_config(SECRET));
        let user_id = Uuid::new_v4();
        let token = jwt::generate_token(&mc.cfg, &user_id.to_string()).expect("token");

        let ctx = resolve_ctx(&mc, &bearer_headers(&token)).expect("valid token");
        assert_eq!(ctx.user_id(), user_id);
    }

    #[tokio::test]
    async fn test_resolve_ctx_expired_token() {
        let mc = mc_without_db(test_config(SECRET));
        // Past the 60s leeway that `jsonwebtoken` allows by default.
        let token = token_with(&mc.cfg, &Uuid::new_v4().to_string(), now_plus(-120));

        let result = resolve_ctx(&mc, &bearer_headers(&token));
        assert!(matches!(result, Err(Error::AuthTokenExpired)), "{result:?}");
    }

    #[tokio::test]
    async fn test_resolve_ctx_wrong_secret() {
        let mc = mc_without_db(test_config(SECRET));
        let other = test_config("another-secret");
        let token = token_with(&other, &Uuid::new_v4().to_string(), now_plus(3600));

        let result = resolve_ctx(&mc, &bearer_headers(&token));
        assert!(
            matches!(result, Err(Error::AuthTokenInvalidFormat)),
            "{result:?}"
        );
    }

    #[tokio::test]
    async fn test_resolve_ctx_sub_not_a_uuid() {
        let mc = mc_without_db(test_config(SECRET));
        let token = token_with(&mc.cfg, "not-a-uuid", now_plus(3600));

        let result = resolve_ctx(&mc, &bearer_headers(&token));
        assert!(
            matches!(result, Err(Error::AuthTokenInvalidFormat)),
            "{result:?}"
        );
    }

    #[tokio::test]
    async fn test_resolve_ctx_no_header() {
        let mc = mc_without_db(test_config(SECRET));

        let result = resolve_ctx(&mc, &HeaderMap::new());
        assert!(
            matches!(result, Err(Error::AuthFailNoAuthHeader)),
            "{result:?}"
        );
    }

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
