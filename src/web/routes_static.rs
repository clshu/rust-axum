use axum::handler::HandlerWithoutStateExt;
use axum::http::StatusCode;
use axum::response::Html;
use axum::routing::{MethodRouter, any_service};
use tower_http::services::ServeDir;

use crate::config::Config;

/// The 404 page, compiled into the binary.
/// It lives outside `SERVICE_WEB_FOLDER`, so it can't be requested as `/404.html`.
const PAGE_404: &str = include_str!("../../web-errors/404.html");

// Return a MethodRouter rather than a full Router,
// since ServeDir is a service.

/// Static files from `SERVICE_WEB_FOLDER`, used as the app's fallback:
/// - `GET /` serves `index.html` (ServeDir appends it for directories).
/// - Existing files are served as is.
/// - Any other path returns the 404 page with status 404.
pub fn serve_dir(config: &Config) -> MethodRouter {
    async fn handle_404() -> (StatusCode, Html<&'static str>) {
        (StatusCode::NOT_FOUND, Html(PAGE_404))
    }

    any_service(ServeDir::new(&config.web_folder).not_found_service(handle_404.into_service()))
}
