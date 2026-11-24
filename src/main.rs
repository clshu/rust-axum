#![allow(unused)]
use crate::log::log_request;
use crate::model::ModelController;

pub use self::error::{Error, Result};

use crate::ctx::Ctx;
use axum::extract::{Path, Query};
use axum::http::{Method, Uri};
use axum::response::{Html, IntoResponse, Response};
use axum::{Json, middleware};
use axum::{Router, routing::get};
use serde::Deserialize;
use serde_json::json;
use tower_http::services::{self, ServeDir, ServeFile};
use tower_http::set_status::SetStatus;
use tracing::{debug, info};
use tracing_subscriber::EnvFilter;
use uuid::Uuid;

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

    let web_folder = std::path::Path::new(&cfg.web_folder);
    let serve_dir =
        ServeDir::new(web_folder).not_found_service(ServeFile::new(web_folder.join("index.html")));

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
        .layer(middleware::map_response(main_response_mapper))
        // Outermost layer (the last `.layer()` runs first): resolve the Ctx before
        // anything else, so `main_response_mapper` and all routes can see it.
        .layer(middleware::from_fn_with_state(
            mc.clone(),
            web::mw_auth::mw_ctx_resolver,
        ))
        .fallback_service(serve_dir); // region:    --- Section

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

// region:    --- Main Response Mapper
async fn main_response_mapper(
    ctx: Option<Ctx>,
    uri: Uri,
    req_method: Method,
    res: Response,
) -> Response {
    debug!("->> {:<12} - main_response_mapper", "RES_MAPPER");
    let uuid = Uuid::new_v4();

    // -- Get eventual response error.
    let service_error = res.extensions().get::<Error>();
    let client_status_error = service_error.map(|se| se.client_status_and_error());

    // -- If client error, build the new response
    let error_response = client_status_error
        .as_ref()
        .map(|(status_code, client_error)| {
            let client_error_body = json!({
                "error": {
                    "type": client_error.as_ref(),
                    "req_uuid": uuid.to_string(),
                  }
            });
            debug!("  ->> client_error_body: {client_error_body}");
            // Build new response from the client_error_body
            (*status_code, Json(client_error_body)).into_response()
        });

    // Build and log the server log line.

    if let Some(service_error) = service_error {
        let client_error = client_status_error.unzip().1;

        // Logging must never break the response.
        let _ = log_request(
            uuid,
            req_method,
            uri,
            ctx,
            Some(service_error),
            client_error,
        )
        .await;
    }

    error_response.unwrap_or(res)
}

// endregion: --- Main Response Mapper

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
