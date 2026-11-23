use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::Response;
use tower_cookies::Cookies;

use crate::model::ModelController;
use crate::util::session::removal_cookie;
use crate::web::AUTH_TOKEN;
use crate::{Error, Result};

/// Require a valid session for every route of the router it is layered on.
pub async fn mw_require_auth(
    State(mc): State<ModelController>,
    cookies: Cookies,
    req: Request,
    next: Next,
) -> Result<Response> {
    println!("->> {:<12} - mw_require_auth", "MIDDLEWARE");

    let token = cookies
        .get(AUTH_TOKEN)
        .map(|c| c.value().to_string())
        .ok_or(Error::AuthFailNoAuthTokenCookie)?;

    // The cookie alone proves nothing: it must match an active, unexpired session.
    if mc.get_session_user_id(&token).await?.is_none() {
        // Dead cookie: have the browser drop it.
        cookies.remove(removal_cookie());
        return Err(Error::AuthFailInvalidSession);
    }

    Ok(next.run(req).await)
}
