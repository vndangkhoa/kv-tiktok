//! Glue from the front door to `following-rs`.

use std::collections::HashMap;
use std::path::Path;

use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::{HeaderValue, StatusCode, header};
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

fn has_stored_cookies() -> bool {
    let p = Path::new("cookies.json");
    if !p.exists() {
        return false;
    }
    let Ok(raw) = std::fs::read_to_string(p) else {
        return false;
    };
    match serde_json::from_str::<serde_json::Value>(&raw) {
        Ok(serde_json::Value::Array(a)) => !a.is_empty(),
        Ok(serde_json::Value::Object(m)) => !m.is_empty(),
        _ => false,
    }
}

/// `route` is the route as wired, `params` its path parameters.
pub async fn handle(route: &str, params: HashMap<String, String>, req: Request) -> Response {
    let path = Path::new("following.json");
    match route {
        "GET /api/following" => {
            let list = following_rs::port::load_following_at(path);
            json_response(StatusCode::OK, &serde_json::json!(list))
        }
        "POST /api/following" => {
            let body_bytes = match to_bytes(req.into_body(), 1024 * 1024).await {
                Ok(b) => b,
                Err(_) => {
                    return json_response(
                        StatusCode::BAD_REQUEST,
                        &serde_json::json!({"detail": "Invalid request body"}),
                    );
                }
            };
            let payload: serde_json::Value = match serde_json::from_slice(&body_bytes) {
                Ok(v) => v,
                Err(e) => {
                    return json_response(
                        StatusCode::UNPROCESSABLE_ENTITY,
                        &serde_json::json!({"detail": format!("Invalid JSON: {e}")}),
                    );
                }
            };
            let Some(username) = payload.get("username").and_then(|v| v.as_str()) else {
                return json_response(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    &serde_json::json!({"detail": "Missing username"}),
                );
            };
            match following_rs::port::add_following_at(path, username) {
                Ok(list) => json_response(
                    StatusCode::OK,
                    &serde_json::json!({"status": "success", "following": list}),
                ),
                Err(e) => json_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    &serde_json::json!({"detail": e}),
                ),
            }
        }
        "DELETE /api/following/{username}" => {
            let username = params.get("username").map(String::as_str).unwrap_or("");
            match following_rs::port::remove_following_at(path, username) {
                Ok(list) => json_response(
                    StatusCode::OK,
                    &serde_json::json!({"status": "success", "following": list}),
                ),
                Err(e) => json_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    &serde_json::json!({"detail": e}),
                ),
            }
        }
        "GET /api/following/feed" => {
            let list = following_rs::port::load_following_at(path);
            if list.is_empty() {
                return json_response(StatusCode::OK, &serde_json::json!([]));
            }
            if !has_stored_cookies() {
                return json_response(
                    StatusCode::UNAUTHORIZED,
                    &serde_json::json!({"detail": "Not authenticated"}),
                );
            }
            let Some((ck, ua)) = super::tiktok_client::load_stored_cookie_header() else {
                return json_response(
                    StatusCode::UNAUTHORIZED,
                    &serde_json::json!({"detail": "Not authenticated"}),
                );
            };
            let mut all_videos = Vec::new();
            for uname in list {
                let mut vids = super::tiktok_client::fetch_user_videos(&uname, &ck, &ua, 5).await;
                all_videos.append(&mut vids);
            }
            json_response(StatusCode::OK, &serde_json::Value::Array(all_videos))
        }
        _ => json_response(
            StatusCode::NOT_FOUND,
            &serde_json::json!({"detail": "Not Found"}),
        ),
    }
}
