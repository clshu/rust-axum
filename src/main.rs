#![allow(unused)]
use crate::model::ModelController;

pub use self::error::{Error, Result};

use axum::extract::{Path, Query};
use axum::middleware;
use axum::response::{Html, IntoResponse, Response};
use axum::{Router, routing::get};
use serde::Deserialize;
use tower_cookies::CookieManagerLayer;
use tower_http::services::{ServeDir, ServeFile};

mod config;
mod db;
mod error;
mod model;
mod util;
mod web;

#[tokio::main]
async fn main() -> Result<()> {
    let serve_dir = ServeDir::new("dist").not_found_service(ServeFile::new("dist/index.html"));

    let cfg = config::build().expect("Read env var failed!");
    // println!("{:?}", cfg);

    let mc = ModelController::new(cfg)
        .await
        .expect("DB Connection failed");

    // Delete expired and revoked sessions at startup, then every hour.
    model::session::spawn_session_cleanup(mc.clone());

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
        .layer(CookieManagerLayer::new())
        .fallback_service(serve_dir); // region:    --- Section

    // endregion: --- Section

    // run our app with hyper, listening globally on port 8080
    let listener = tokio::net::TcpListener::bind("127.0.0.1:8080")
        .await
        .unwrap();
    println!("->> LISTENING on 127.0.0.1:8080");
    axum::serve(listener, app).await.unwrap();

    Ok(())
}

/// Routes apis that require verifying cookies
fn check_apis(mc: ModelController) -> Router {
    Router::new()
        .merge(web::routes_ticket::routes(mc.clone()))
        .merge(web::routes_user::routes(mc.clone()))
}

// region:    --- Main Response Mapper
async fn main_response_mapper(res: Response) -> Response {
    println!("->> {:<12} - main_response_mapper", "RES_MAPPER");

    println!();

    res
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
    println!("->> {:<12} - handler_hello - {params:?}", "HANDLER");

    let name = params.name.as_deref().unwrap_or("World");
    Html(format!("Hello, <strong>{name}!<strong>"))
}

async fn handler_hello2(Path(name): Path<String>) -> impl IntoResponse {
    println!("->> {:<12} - handler_hello2 - {name:?}", "HANDLER");

    Html(format!("Hello, <strong>{name}!<strong>"))
}

// endregion: --- Handler Hello
