use axum::Json;
use axum::http::{Method, Uri};
use axum::response::{IntoResponse, Response};
use serde_json::json;
use tracing::debug;
use uuid::Uuid;

use crate::Error;
use crate::ctx::Ctx;
use crate::log::log_request;

/// Response mapper for the whole app, used with `axum::middleware::map_response`.
/// If a handler or middleware put an `Error` in the response extensions, replace the
/// response with the client-facing error body, and log the request.
pub async fn mw_response_map(
    ctx: Option<Ctx>,
    uri: Uri,
    req_method: Method,
    res: Response,
) -> Response {
    debug!("->> {:<12} - mw_response_map", "RES_MAPPER");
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

    // -- Build and log the server log line.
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
