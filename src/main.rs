#![allow(unused)]
use crate::model::ModelController;

pub use self::error::{Error, Result};

use axum::extract::{Path, Query};
use axum::response::{Html, IntoResponse, Response};
use axum::middleware;
use axum::{Router, routing::get};
use serde::Deserialize;
use tower_http::services::{self, ServeDir, ServeFile};
use tower_http::set_status::SetStatus;
use tracing::{debug, info};
use tracing_subscriber::EnvFilter;

mod config;
mod ctx;
mod db;
mod error;
mod log;
mod model;
mod util;
mod web;

#[tokio::main]
async fn main() -> Result<()> {
    // Load env files first, so everything below (incl. RUST_LOG for tracing) sees them.
    config::load_env_files().expect("Load env files failed!");

    tracing_subscriber::fmt()
        .without_time() // For early local development
        .with_target(false)
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    let cfg = config::build().expect("Read env var failed!");

    // Build before `cfg` is moved into the ModelController.
    let routes_static = web::routes_static::serve_dir(&cfg);

    let mc = ModelController::new(cfg)
        .await
        .expect("DB Connection failed");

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
        .fallback_service(routes_static); // region:    --- Section

    // endregion: --- Section

    // run our app with hyper, listening globally on port 8080
    let listener = tokio::net::TcpListener::bind("127.0.0.1:8080")
        .await
        .unwrap();
    info!("->> LISTENING on 127.0.0.1:8080");
    axum::serve(listener, app).await.unwrap();

    Ok(())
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
