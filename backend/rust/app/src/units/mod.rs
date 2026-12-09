//! Written by `rust-anything app lift`: every route is answered in Rust.

use std::collections::HashMap;

use axum::Router;
use axum::extract::Request;
use axum::response::Response;
use axum::routing::{any, delete, get, post};

mod auth_service;
mod config;
mod download_service;
mod feed;
mod following;
mod spa_service;
mod tiktok_client;
mod user;

/// The parameters of `route` (`/users/{id}`, `/users/id{id}`, `/files/{*rest}`) in `path`, percent-decoded; one
/// whose escapes are not UTF-8 stays as sent.
#[allow(dead_code)]
pub(crate) fn path_params(route: &str, path: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut segments = path.trim_start_matches('/').split('/');
    for part in route.trim_start_matches('/').split('/') {
        let segment = segments.next().unwrap_or_default();
        let Some((prefix, name, suffix)) = param(part) else {
            continue;
        };
        if let Some(name) = name.strip_prefix('*') {
            let rest: Vec<&str> = std::iter::once(segment).chain(segments.by_ref()).collect();
            let rest = rest.join("/");
            out.insert(
                name.to_string(),
                decode(rest.strip_prefix(&prefix).unwrap_or(&rest)),
            );
            break;
        }
        let value = segment
            .strip_prefix(&prefix)
            .and_then(|v| v.strip_suffix(&suffix))
            .unwrap_or(segment);
        out.insert(name.to_string(), decode(value));
    }
    out
}

#[allow(dead_code)]
fn param(part: &str) -> Option<(String, &str, String)> {
    let unescape = |text: &str| text.replace("{{", "{").replace("}}", "}");
    let mut at = 0;
    while let Some(i) = part[at..].find('{').map(|i| at + i) {
        if part[i..].starts_with("{{") {
            at = i + 2;
            continue;
        }
        let end = i + part[i..].find('}')?;
        return Some((
            unescape(&part[..i]),
            &part[i + 1..end],
            unescape(&part[end + 1..]),
        ));
    }
    None
}

#[allow(dead_code)]
fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |at: usize| bytes.get(at).and_then(|b| char::from(*b).to_digit(16));
        if bytes[i] == b'%'
            && let (Some(high), Some(low)) = (hex(i + 1), hex(i + 2))
        {
            out.push((high * 16 + low) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_string())
}

pub fn router() -> Router {
    Router::new()
        .route("/api/auth/admin-check", get(route_5).fallback(fallback))
        .route(
            "/api/auth/admin-get-cookies",
            get(route_7).fallback(fallback),
        )
        .route("/api/auth/admin-login", post(route_4).fallback(fallback))
        .route(
            "/api/auth/admin-update-cookies",
            post(route_6).fallback(fallback),
        )
        .route("/api/auth/browser-login", post(route_9).fallback(fallback))
        .route("/api/auth/check-vnc", get(route_11).fallback(fallback))
        .route("/api/auth/credentials", post(route_3).fallback(fallback))
        .route("/api/auth/login", post(route_8).fallback(fallback))
        .route("/api/auth/logout", post(route_2).fallback(fallback))
        .route("/api/auth/start-vnc", post(route_10).fallback(fallback))
        .route("/api/auth/status", get(route_1).fallback(fallback))
        .route("/api/auth/stop-vnc", post(route_12).fallback(fallback))
        .route("/api/config", any(route_0))
        .route("/api/download", post(route_28).fallback(fallback))
        .route(
            "/api/download/file/{video_id}",
            get(route_29).fallback(fallback),
        )
        .route("/api/feed", get(route_22).post(route_23).fallback(fallback))
        .route("/api/feed/cache", delete(route_25).fallback(fallback))
        .route("/api/feed/cache-stats", get(route_24).fallback(fallback))
        .route("/api/feed/proxy", get(route_26).fallback(fallback))
        .route("/api/feed/thin-proxy", get(route_27).fallback(fallback))
        .route(
            "/api/following",
            get(route_13).post(route_14).fallback(fallback),
        )
        .route("/api/following/feed", get(route_16).fallback(fallback))
        .route(
            "/api/following/{username}",
            delete(route_15).fallback(fallback),
        )
        .route("/api/user/profile", get(route_17).fallback(fallback))
        .route("/api/user/profiles", get(route_18).fallback(fallback))
        .route("/api/user/search", get(route_20).fallback(fallback))
        .route("/api/user/suggested", get(route_21).fallback(fallback))
        .route("/api/user/videos", get(route_19).fallback(fallback))
        .route("/health", get(route_30).fallback(fallback))
        .fallback(fallback)
}

async fn route_0(req: Request) -> Response {
    config::handle("/api/config", HashMap::new(), req).await
}

async fn route_1(req: Request) -> Response {
    config::handle("GET /api/auth/status", HashMap::new(), req).await
}

async fn route_2(req: Request) -> Response {
    config::handle("POST /api/auth/logout", HashMap::new(), req).await
}

async fn route_3(req: Request) -> Response {
    config::handle("POST /api/auth/credentials", HashMap::new(), req).await
}

async fn route_4(req: Request) -> Response {
    config::handle("POST /api/auth/admin-login", HashMap::new(), req).await
}

async fn route_5(req: Request) -> Response {
    config::handle("GET /api/auth/admin-check", HashMap::new(), req).await
}

async fn route_6(req: Request) -> Response {
    config::handle("POST /api/auth/admin-update-cookies", HashMap::new(), req).await
}

async fn route_7(req: Request) -> Response {
    config::handle("GET /api/auth/admin-get-cookies", HashMap::new(), req).await
}

async fn route_8(req: Request) -> Response {
    config::handle("POST /api/auth/login", HashMap::new(), req).await
}

async fn route_9(req: Request) -> Response {
    config::handle("POST /api/auth/browser-login", HashMap::new(), req).await
}

async fn route_10(req: Request) -> Response {
    config::handle("POST /api/auth/start-vnc", HashMap::new(), req).await
}

async fn route_11(req: Request) -> Response {
    config::handle("GET /api/auth/check-vnc", HashMap::new(), req).await
}

async fn route_12(req: Request) -> Response {
    config::handle("POST /api/auth/stop-vnc", HashMap::new(), req).await
}

async fn route_13(req: Request) -> Response {
    following::handle("GET /api/following", HashMap::new(), req).await
}

async fn route_14(req: Request) -> Response {
    following::handle("POST /api/following", HashMap::new(), req).await
}

async fn route_15(req: Request) -> Response {
    following::handle(
        "DELETE /api/following/{username}",
        path_params("/api/following/{username}", req.uri().path()),
        req,
    )
    .await
}

async fn route_16(req: Request) -> Response {
    following::handle("GET /api/following/feed", HashMap::new(), req).await
}

async fn route_17(req: Request) -> Response {
    user::handle("GET /api/user/profile", HashMap::new(), req).await
}

async fn route_18(req: Request) -> Response {
    user::handle("GET /api/user/profiles", HashMap::new(), req).await
}

async fn route_19(req: Request) -> Response {
    user::handle("GET /api/user/videos", HashMap::new(), req).await
}

async fn route_20(req: Request) -> Response {
    user::handle("GET /api/user/search", HashMap::new(), req).await
}

async fn route_21(req: Request) -> Response {
    user::handle("GET /api/user/suggested", HashMap::new(), req).await
}

async fn route_22(req: Request) -> Response {
    feed::handle("GET /api/feed", HashMap::new(), req).await
}

async fn route_23(req: Request) -> Response {
    feed::handle("POST /api/feed", HashMap::new(), req).await
}

async fn route_24(req: Request) -> Response {
    feed::handle("GET /api/feed/cache-stats", HashMap::new(), req).await
}

async fn route_25(req: Request) -> Response {
    feed::handle("DELETE /api/feed/cache", HashMap::new(), req).await
}

async fn route_26(req: Request) -> Response {
    feed::handle("GET /api/feed/proxy", HashMap::new(), req).await
}

async fn route_27(req: Request) -> Response {
    feed::handle("GET /api/feed/thin-proxy", HashMap::new(), req).await
}

async fn route_28(req: Request) -> Response {
    feed::handle("POST /api/download", HashMap::new(), req).await
}

async fn route_29(req: Request) -> Response {
    feed::handle(
        "GET /api/download/file/{video_id}",
        path_params("/api/download/file/{video_id}", req.uri().path()),
        req,
    )
    .await
}

async fn route_30(req: Request) -> Response {
    feed::handle("GET /health", HashMap::new(), req).await
}

async fn fallback(req: Request) -> Response {
    feed::handle("*", HashMap::new(), req).await
}
