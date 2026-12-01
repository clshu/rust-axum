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

// region:    --- Tests
#[cfg(test)]
mod tests {
    use axum::Router;
    use axum::body::Body;
    use axum::http::header::AUTHORIZATION;
    use axum::http::{Request, StatusCode};
    use axum::middleware;
    use axum::routing::get;
    use serde_json::Value;
    use tower::ServiceExt;
    use uuid::Uuid;

    use crate::model::ModelController;
    use crate::model::test_support::{mc_without_db, now_plus, test_config, token_with};
    use crate::{model, web};

    /// Routes that fail in known ways, behind the same middlewares as the app.
    fn test_app(mc: ModelController) -> Router {
        let private = Router::new()
            .route("/private", get(async || "secret"))
            .route_layer(middleware::from_fn_with_state(
                mc.clone(),
                web::mw_auth::mw_require_auth,
            ));

        Router::new()
            .route("/ok", get(async || "ok"))
            .route(
                "/login-fail",
                get(async || Err::<(), _>(web::Error::LoginFail)),
            )
            .route(
                "/not-found",
                get(async || {
                    Err::<(), crate::Error>(model::Error::NotFound { id: "x".into() }.into())
                }),
            )
            .route(
                "/internal",
                get(async || {
                    Err::<(), crate::Error>(
                        model::Error::TicketCreateFail {
                            msg: "db is down".into(),
                        }
                        .into(),
                    )
                }),
            )
            .nest("/api", private)
            .layer(middleware::map_response(super::mw_response_map))
            .layer(middleware::from_fn_with_state(
                mc,
                web::mw_auth::mw_ctx_resolver,
            ))
    }

    async fn send(path: &str, authorization: Option<&str>) -> (StatusCode, String) {
        let app = test_app(mc_without_db(test_config("mw-response-test-secret")));
        send_to(app, path, authorization).await
    }

    async fn send_to(app: Router, path: &str, authorization: Option<&str>) -> (StatusCode, String) {
        let mut req = Request::builder().uri(path);
        if let Some(authorization) = authorization {
            req = req.header(AUTHORIZATION, authorization);
        }
        let res = app
            .oneshot(req.body(Body::empty()).expect("request"))
            .await
            .expect("infallible");

        let status = res.status();
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .expect("body");
        (
            status,
            String::from_utf8(bytes.to_vec()).expect("utf-8 body"),
        )
    }

    /// Check the body is exactly `{"error": {"type": <client_error>, "req_uuid": <uuid>}}`,
    /// so no internal detail reaches the client.
    fn check_error_body(body: &str, client_error: &str) {
        let body: Value = serde_json::from_str(body).expect("JSON error body");
        let top = body.as_object().expect("object body");
        assert_eq!(top.len(), 1, "only `error` at the top: {body}");

        let error = body["error"].as_object().expect("`error` object");
        assert_eq!(error.len(), 2, "only `type` and `req_uuid`: {body}");
        assert_eq!(body["error"]["type"], client_error, "{body}");
        let req_uuid = body["error"]["req_uuid"].as_str().expect("req_uuid string");
        Uuid::parse_str(req_uuid).expect("req_uuid is a uuid");
    }

    #[tokio::test]
    async fn test_success_passes_through() {
        let (status, body) = send("/ok", None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, "ok");
    }

    #[tokio::test]
    async fn test_web_error_body() {
        let (status, body) = send("/login-fail", None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        check_error_body(&body, "LOGIN_FAIL");
    }

    #[tokio::test]
    async fn test_model_error_body() {
        let (status, body) = send("/not-found", None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        check_error_body(&body, "NOT_FOUND");
    }

    #[tokio::test]
    async fn test_internal_error_hides_details() {
        let (status, body) = send("/internal", None).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        check_error_body(&body, "SERVICE_ERROR");
        assert!(
            !body.contains("db is down"),
            "internal detail leaked: {body}"
        );
    }

    #[tokio::test]
    async fn test_private_route_without_token() {
        let (status, body) = send("/api/private", None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        check_error_body(&body, "NO_AUTH");
    }

    #[tokio::test]
    async fn test_private_route_expired_token() {
        let cfg = test_config("mw-response-test-secret");
        let token = token_with(&cfg, &Uuid::new_v4().to_string(), now_plus(-120));
        let app = test_app(mc_without_db(cfg));

        let (status, body) = send_to(app, "/api/private", Some(&format!("Bearer {token}"))).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        check_error_body(&body, "NO_AUTH");
    }

    #[tokio::test]
    async fn test_private_route_valid_token() {
        let cfg = test_config("mw-response-test-secret");
        let token = token_with(&cfg, &Uuid::new_v4().to_string(), now_plus(3600));
        let app = test_app(mc_without_db(cfg));

        let (status, body) = send_to(app, "/api/private", Some(&format!("Bearer {token}"))).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, "secret");
    }
}
// endregion: --- Tests
