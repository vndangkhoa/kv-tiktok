//! Glue from the front door to `config-rs`.

use std::collections::HashMap;
use std::path::Path;

use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::Response;

fn json_response(status: StatusCode, body: &serde_json::Value) -> Response {
    let bytes = serde_json::to_vec(body).unwrap_or_else(|_| b"{}".to_vec());
    let mut resp = Response::new(Body::from(bytes));
    *resp.status_mut() = status;
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    resp.headers_mut()
        .insert(header::VARY, HeaderValue::from_static("Origin"));
    resp
}

/// `route` is the route as wired (`/api/config`, `GET /api/config`, `PATCH /api/config`, `/api/auth/*`).
pub async fn handle(route: &str, params: HashMap<String, String>, req: Request) -> Response {
    if route.contains("/api/auth/") {
        return super::auth_service::handle(route, params, req).await;
    }
    let cfg_path = Path::new("config.json");
    let mut stdout = String::new();
    let is_get =
        route == "GET /api/config" || (route == "/api/config" && *req.method() == Method::GET);
    let is_patch =
        route == "PATCH /api/config" || (route == "/api/config" && *req.method() == Method::PATCH);
    if is_get {
        let cfg = config_rs::port::load_config_at(cfg_path, &mut stdout);
        return json_response(StatusCode::OK, &cfg);
    }
    if is_patch {
        let body_bytes = match to_bytes(req.into_body(), 1024 * 1024).await {
            Ok(b) => b,
            Err(_) => {
                return json_response(
                    StatusCode::BAD_REQUEST,
                    &serde_json::json!({"detail": "Invalid request body"}),
                );
            }
        };
        let updates: serde_json::Value = match serde_json::from_slice(&body_bytes) {
            Ok(v) => v,
            Err(e) => {
                return json_response(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    &serde_json::json!({"detail": format!("Invalid JSON: {e}")}),
                );
            }
        };
        let updated = config_rs::port::patch_config_at(cfg_path, &updates, &mut stdout);
        return json_response(StatusCode::OK, &updated);
    }
    if route == "/api/config" {
        return json_response(
            StatusCode::METHOD_NOT_ALLOWED,
            &serde_json::json!({"detail": "Method Not Allowed"}),
        );
    }
    json_response(
        StatusCode::NOT_FOUND,
        &serde_json::json!({"detail": "Not Found"}),
    )
}
