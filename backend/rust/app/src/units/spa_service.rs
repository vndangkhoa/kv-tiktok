//! Pure Rust port of `main.py` health check, CORS preflight, and React `frontend/dist` SPA serving.

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use axum::body::Body;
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

/// Determine static MIME type from file extension.
#[must_use]
pub fn mime_for_path(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "json" => "application/json",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "mp4" => "video/mp4",
        _ => "application/octet-stream",
    }
}

fn resolve_frontend_dir() -> Option<PathBuf> {
    if let Ok(env_dir) = std::env::var("FRONTEND_DIR") {
        let p = PathBuf::from(env_dir);
        if p.is_dir() {
            return Some(p);
        }
    }
    for candidate in ["frontend/dist", "../frontend/dist"] {
        let p = Path::new(candidate);
        if p.is_dir() {
            return Some(p.to_path_buf());
        }
    }
    None
}

/// Resolve a relative URL path inside `dist_root`, rejecting traversal outside `dist_root`.
#[must_use]
pub fn resolve_safe_asset(dist_root: &Path, req_path: &str) -> Option<PathBuf> {
    let rel = req_path.trim_start_matches('/');
    if rel.is_empty() || rel.contains("..") || rel.contains('\\') {
        return None;
    }
    let root_canon = std::fs::canonicalize(dist_root).ok()?;
    let target = dist_root.join(rel);
    let target_canon = std::fs::canonicalize(&target).ok()?;
    if target_canon.starts_with(&root_canon) && target_canon.is_file() {
        Some(target_canon)
    } else {
        None
    }
}

fn serve_static_file(path: &Path) -> Response {
    let Ok(bytes) = std::fs::read(path) else {
        return json_response(
            StatusCode::NOT_FOUND,
            &serde_json::json!({"detail": "Not Found"}),
        );
    };
    let len = bytes.len();
    let mut resp = Response::new(Body::from(bytes));
    *resp.status_mut() = StatusCode::OK;
    let h = resp.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(mime_for_path(path)),
    );
    if let Ok(len_val) = HeaderValue::from_str(&len.to_string()) {
        h.insert(header::CONTENT_LENGTH, len_val);
    }
    resp
}

/// Handle `GET /health` and `*` (CORS preflight, `/assets`, SPA fallback).
pub async fn handle(route: &str, _params: HashMap<String, String>, req: Request) -> Response {
    if route == "GET /health" {
        return json_response(StatusCode::OK, &serde_json::json!({"status": "ok"}));
    }

    if req.method() == Method::OPTIONS {
        let mut resp = Response::new(Body::empty());
        *resp.status_mut() = StatusCode::OK;
        let h = resp.headers_mut();
        h.insert(
            header::ACCESS_CONTROL_ALLOW_ORIGIN,
            HeaderValue::from_static("*"),
        );
        h.insert(
            header::ACCESS_CONTROL_ALLOW_METHODS,
            HeaderValue::from_static("*"),
        );
        h.insert(
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            HeaderValue::from_static("*"),
        );
        h.insert(header::VARY, HeaderValue::from_static("Origin"));
        return resp;
    }

    let path = req.uri().path();
    if path.starts_with("/api/") {
        return json_response(
            StatusCode::NOT_FOUND,
            &serde_json::json!({"detail": "Not Found"}),
        );
    }

    if let Some(dist_root) = resolve_frontend_dir() {
        if let Some(file_path) = resolve_safe_asset(&dist_root, path) {
            return serve_static_file(&file_path);
        }
        let index_path = dist_root.join("index.html");
        if index_path.is_file() {
            return serve_static_file(&index_path);
        }
    }

    json_response(
        StatusCode::NOT_FOUND,
        &serde_json::json!({"detail": "Not Found"}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mime_detection_covers_spa_assets() {
        assert_eq!(
            mime_for_path(Path::new("index.html")),
            "text/html; charset=utf-8"
        );
        assert_eq!(
            mime_for_path(Path::new("app.js")),
            "application/javascript; charset=utf-8"
        );
        assert_eq!(
            mime_for_path(Path::new("style.css")),
            "text/css; charset=utf-8"
        );
        assert_eq!(mime_for_path(Path::new("logo.png")), "image/png");
    }

    #[test]
    fn safe_asset_rejects_traversal() {
        let dir = std::env::temp_dir().join(format!("kv_tiktok_spa_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let idx = dir.join("index.html");
        let _ = std::fs::write(&idx, b"<html></html>");

        assert!(resolve_safe_asset(&dir, "/index.html").is_some());
        assert!(resolve_safe_asset(&dir, "/../etc/passwd").is_none());
        assert!(resolve_safe_asset(&dir, "/").is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
