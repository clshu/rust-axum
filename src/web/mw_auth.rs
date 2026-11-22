use crate::web::AUTH_TOKEN;
use axum::{extract::Request, middleware::Next, response::Response};
use tower_cookies::Cookies;

use crate::Result;

pub async fn mw_require_auth(cookies: Cookies, req: Request, next: Next) -> Result<Response> {
    println!("->> {:<12} - mw_require_auth", "MIDDLEWARE");
    let auth_token = cookies.get(AUTH_TOKEN).map(|c| c.value().to_string());

    auth_token.ok_or(crate::Error::AUTHFailNoAuthTokenCookie)?;

    Ok(next.run(req).await)
}
