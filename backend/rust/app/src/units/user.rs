//! Glue from the front door to `user-rs` and `crate::tiktok_client`.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;

use super::tiktok_client;

static SUGGESTED_CACHE: Mutex<Option<(Instant, Vec<serde_json::Value>)>> = Mutex::new(None);
const SUGGESTED_TTL: Duration = Duration::from_secs(3600);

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

fn query_params(uri: &axum::http::Uri) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Some(q) = uri.query() else {
        return map;
    };
    for pair in q.split('&') {
        let mut it = pair.splitn(2, '=');
        let k = it.next().unwrap_or("");
        let v = it.next().unwrap_or("");
        if !k.is_empty() {
            map.insert(percent_decode(k), percent_decode(v));
        }
    }
    map
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(val) = u8::from_str_radix(&String::from_utf8_lossy(&bytes[i + 1..i + 3]), 16)
        {
            out.push(val);
            i += 3;
            continue;
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Handle `/api/user/*` routes.
pub async fn handle(route: &str, _params: HashMap<String, String>, req: Request) -> Response {
    let q = query_params(req.uri());

    match route {
        "GET /api/user/profile" => {
            let Some(username) = q.get("username").filter(|s| !s.is_empty()) else {
                return json_response(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    &serde_json::json!({"detail": "Missing username"}),
                );
            };
            let Some((cookie_hdr, ua)) = tiktok_client::load_stored_cookie_header() else {
                return json_response(
                    StatusCode::UNAUTHORIZED,
                    &serde_json::json!({"detail": "Not authenticated"}),
                );
            };
            let profile = tiktok_client::fetch_user_profile(username, &cookie_hdr, &ua).await;
            json_response(StatusCode::OK, &profile)
        }
        "GET /api/user/profiles" => {
            let Some(usernames_raw) = q.get("usernames").filter(|s| !s.is_empty()) else {
                return json_response(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    &serde_json::json!({"detail": "Missing usernames"}),
                );
            };
            let list: Vec<String> = usernames_raw
                .split(',')
                .map(|s| s.trim().trim_start_matches('@').to_owned())
                .filter(|s| !s.is_empty())
                .collect();
            if list.len() > 20 {
                return json_response(
                    StatusCode::BAD_REQUEST,
                    &serde_json::json!({"detail": "Max 20 usernames at once"}),
                );
            }
            let Some((cookie_hdr, ua)) = tiktok_client::load_stored_cookie_header() else {
                return json_response(
                    StatusCode::UNAUTHORIZED,
                    &serde_json::json!({"detail": "Not authenticated"}),
                );
            };
            let mut profiles = Vec::with_capacity(list.len());
            for uname in list {
                profiles.push(tiktok_client::fetch_user_profile(&uname, &cookie_hdr, &ua).await);
            }
            json_response(StatusCode::OK, &serde_json::Value::Array(profiles))
        }
        "GET /api/user/videos" => {
            let Some(username) = q.get("username").filter(|s| !s.is_empty()) else {
                return json_response(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    &serde_json::json!({"detail": "Missing username"}),
                );
            };
            let limit: usize = q
                .get("limit")
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(10)
                .clamp(1, 60);
            let Some((cookie_hdr, ua)) = tiktok_client::load_stored_cookie_header() else {
                return json_response(
                    StatusCode::UNAUTHORIZED,
                    &serde_json::json!({"detail": "Not authenticated"}),
                );
            };
            let start = Instant::now();
            let clean = username.trim_start_matches('@');
            let videos = tiktok_client::fetch_user_videos(clean, &cookie_hdr, &ua, limit).await;
            let count = videos.len();
            let duration_ms = start.elapsed().as_millis() as u64;
            json_response(
                StatusCode::OK,
                &serde_json::json!({
                    "username": clean,
                    "videos": videos,
                    "count": count,
                    "source": "api",
                    "duration_ms": duration_ms,
                }),
            )
        }
        "GET /api/user/search" => {
            let Some(query) = q.get("query").filter(|s| !s.is_empty()) else {
                return json_response(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    &serde_json::json!({"detail": "Missing query"}),
                );
            };
            let limit: usize = q
                .get("limit")
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(20)
                .clamp(1, 60);
            let cursor: usize = q
                .get("cursor")
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(0);
            let Some((cookie_hdr, ua)) = tiktok_client::load_stored_cookie_header() else {
                return json_response(
                    StatusCode::UNAUTHORIZED,
                    &serde_json::json!({"detail": "Not authenticated"}),
                );
            };
            let start = Instant::now();
            let (videos, source) =
                tiktok_client::search_videos(query, &cookie_hdr, &ua, limit, cursor).await;
            let count = videos.len();
            let duration_ms = start.elapsed().as_millis() as u64;
            json_response(
                StatusCode::OK,
                &serde_json::json!({
                    "query": query,
                    "videos": videos,
                    "count": count,
                    "cursor": cursor + count,
                    "source": source,
                    "duration_ms": duration_ms,
                }),
            )
        }
        "GET /api/user/suggested" => {
            let limit: usize = q
                .get("limit")
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(50)
                .clamp(10, 100);
            if let Ok(guard) = SUGGESTED_CACHE.lock()
                && let Some((ts, cached)) = guard.as_ref()
                && ts.elapsed() < SUGGESTED_TTL
                && !cached.is_empty()
            {
                return json_response(
                    StatusCode::OK,
                    &serde_json::json!({
                        "accounts": cached.iter().take(limit).cloned().collect::<Vec<_>>(),
                        "cached": true,
                    }),
                );
            }
            let fallback = user_rs::port::fallback_accounts_slice(limit);
            json_response(
                StatusCode::OK,
                &serde_json::json!({
                    "accounts": fallback,
                    "cached": false,
                    "fallback": true,
                }),
            )
        }
        _ => json_response(
            StatusCode::NOT_FOUND,
            &serde_json::json!({"detail": "Not Found"}),
        ),
    }
}
