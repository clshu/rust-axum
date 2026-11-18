#![allow(unused)]
use axum::response::{Html, IntoResponse};
use axum::{Router, routing::get};

#[tokio::main]
async fn main() {
    // build our application with a single route
    let app = Router::new().route("/hello", get(handler_hello));

    // run our app with hyper, listening globally on port 8080
    let listener = tokio::net::TcpListener::bind("127.0.0.1:8080")
        .await
        .unwrap();
    println!("->> LISTENING on 127.0.0.1:8080");
    axum::serve(listener, app).await.unwrap();
}

// region:    --- Handler Hello

async fn handler_hello() -> impl IntoResponse {
    print!("--> {:<12} - handler_hello", "HANDLER");

    Html("Hello, <strong>World!<strong>")
}

// endregion: --- Handler Hello
