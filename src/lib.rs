#![allow(unused)]
//! The app as a library, so `main.rs` and the integration tests in `tests/`
//! start the same server.

use axum::extract::{Path, Query};
use axum::middleware;
use axum::response::{Html, IntoResponse};
use axum::{Router, routing::get};
use serde::Deserialize;
use tokio::net::TcpListener;
use tracing::{debug, info};

pub use self::error::{Error, Result};
pub use self::model::ModelController;

pub mod config;
mod ctx;
mod db;
pub mod dev_db;
mod error;
mod log;
mod model;
mod util;
mod web;

/// Connect to the database of `cfg`, then serve the app on `listener` until `shutdown` completes.
/// In-flight requests are finished first.
pub async fn serve<F>(cfg: config::Config, listener: TcpListener, shutdown: F) -> anyhow::Result<()>
where
    F: Future<Output = ()> + Send + 'static,
{
    let app = app(cfg).await?;

    info!("->> LISTENING on {}", listener.local_addr()?);
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown)
        .await?;

    Ok(())
}

/// The full app: routes, middlewares and the static files fallback.
pub async fn app(cfg: config::Config) -> anyhow::Result<Router> {
    // Build before `cfg` is moved into the ModelController.
    let routes_static = web::routes_static::serve_dir(&cfg);

    let mc = ModelController::new(cfg).await?;

    let routes_api = check_apis(mc.clone()).route_layer(middleware::from_fn_with_state(
        mc.clone(),
        web::mw_auth::mw_require_auth,
    ));

    let app = Router::new()
        .merge(routes_hello())
        .merge(web::routes_login::routes(mc.clone()))
        .merge(web::routes_user::routes_create_user(mc.clone()))
        .nest("/api", routes_api)
        .layer(middleware::map_response(web::mw_response::mw_response_map))
        // Outermost layer (the last `.layer()` runs first): resolve the Ctx before
        // anything else, so `mw_response_map` and all routes can see it.
        .layer(middleware::from_fn_with_state(
            mc.clone(),
            web::mw_auth::mw_ctx_resolver,
        ))
        .fallback_service(routes_static);

    Ok(app)
}

/// Routes apis that require verifying tokens
fn check_apis(mc: ModelController) -> Router {
    Router::new()
        .merge(web::routes_ticket::routes(mc.clone()))
        .merge(web::routes_user::routes(mc.clone()))
}

// region:    --- Routes Hello
fn routes_hello() -> Router {
    Router::new()
        .route("/hello", get(handler_hello))
        .route("/hello2/{name}", get(handler_hello2))
}

// endregion: --- Routes Hello

// region:    --- Handler Hello

#[derive(Debug, Deserialize)]
struct HelloParams {
    name: Option<String>,
}

async fn handler_hello(Query(params): Query<HelloParams>) -> impl IntoResponse {
    debug!("->> {:<12} - handler_hello - {params:?}", "HANDLER");

    let name = params.name.as_deref().unwrap_or("World");
    Html(format!("Hello, <strong>{name}!<strong>"))
}

async fn handler_hello2(Path(name): Path<String>) -> impl IntoResponse {
    debug!("->> {:<12} - handler_hello2 - {name:?}", "HANDLER");

    Html(format!("Hello, <strong>{name}!<strong>"))
}

// endregion: --- Handler Hello
