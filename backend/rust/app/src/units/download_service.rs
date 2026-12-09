//! Pure Rust port of `api/routes/download.py` and `core/download_service.py`.

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;

use super::tiktok_client;

const DOWNLOAD_DIR: &str = "downloads";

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

fn is_safe_video_id(video_id: &str) -> bool {
    !video_id.is_empty()
        && !video_id.contains('/')
        && !video_id.contains('\\')
        && !video_id.contains("..")
}

/// Find a file in `dir` whose filename starts with `video_id`.
#[must_use]
pub fn find_downloaded_file_in(dir: &Path, video_id: &str) -> Option<(PathBuf, String)> {
    if !is_safe_video_id(video_id) || !dir.exists() {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file()
            && let Some(name) = p.file_name().and_then(|n| n.to_str())
            && name.starts_with(video_id)
        {
            let owned = name.to_owned();
            return Some((p, owned));
        }
    }
    None
}

/// Handle `POST /api/download` and `GET /api/download/file/{video_id}`.
pub async fn handle(route: &str, params: HashMap<String, String>, req: Request) -> Response {
    let dir = Path::new(DOWNLOAD_DIR);
    match route {
        "POST /api/download" => {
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
            let Some(url) = payload.get("url").and_then(|v| v.as_str()) else {
                return json_response(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    &serde_json::json!({"detail": "Missing url"}),
                );
            };
            let cdn_url = payload.get("cdn_url").and_then(|v| v.as_str());

            if let Err(e) = std::fs::create_dir_all(dir) {
                return json_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    &serde_json::json!({"detail": e.to_string()}),
                );
            }

            let creds = tiktok_client::load_stored_cookie_header();
            let (ck, ua) = match creds.as_ref() {
                Some((c, u)) => (Some(c.as_str()), Some(u.as_str())),
                None => (None, None),
            };
            let bytes = match tiktok_client::download_video_bytes(url, cdn_url, ck, ua).await {
                Ok(b) => b,
                Err(e) => {
                    return json_response(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        &serde_json::json!({"detail": e}),
                    );
                }
            };

            let video_id = feed_rs::port::extract_video_id(url);
            let filename_only = format!("{video_id}.mp4");
            let file_path = dir.join(&filename_only);
            if let Err(e) = std::fs::write(&file_path, bytes) {
                return json_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    &serde_json::json!({"detail": e.to_string()}),
                );
            }

            json_response(
                StatusCode::OK,
                &serde_json::json!({
                    "status": "success",
                    "filename": file_path.to_string_lossy(),
                    "title": video_id,
                    "id": video_id,
                }),
            )
        }
        "GET /api/download/file/{video_id}" => {
            let video_id = params.get("video_id").map(String::as_str).unwrap_or("");
            if !is_safe_video_id(video_id) {
                return json_response(
                    StatusCode::BAD_REQUEST,
                    &serde_json::json!({"detail": "Invalid video_id"}),
                );
            }
            let Some((file_path, filename)) = find_downloaded_file_in(dir, video_id) else {
                return json_response(
                    StatusCode::NOT_FOUND,
                    &serde_json::json!({"detail": "File not found"}),
                );
            };
            let Ok(bytes) = std::fs::read(&file_path) else {
                return json_response(
                    StatusCode::NOT_FOUND,
                    &serde_json::json!({"detail": "File not found"}),
                );
            };
            let len = bytes.len();
            let mut resp = Response::new(Body::from(bytes));
            *resp.status_mut() = StatusCode::OK;
            let h = resp.headers_mut();
            h.insert(header::CONTENT_TYPE, HeaderValue::from_static("video/mp4"));
            h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
            h.insert(header::VARY, HeaderValue::from_static("Origin"));
            if let Ok(len_val) = HeaderValue::from_str(&len.to_string()) {
                h.insert(header::CONTENT_LENGTH, len_val);
            }
            if let Ok(cd_val) =
                HeaderValue::from_str(&format!("attachment; filename=\"{filename}\""))
            {
                h.insert(header::CONTENT_DISPOSITION, cd_val);
            }
            resp
        }
        _ => json_response(
            StatusCode::NOT_FOUND,
            &serde_json::json!({"detail": "Not Found"}),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_downloaded_file_rejects_traversal_and_finds_match() {
        let dir = std::env::temp_dir().join(format!("kv_tiktok_dl_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let sample = dir.join("77001122.mp4");
        let _ = std::fs::write(&sample, b"mp4bytes");

        assert!(find_downloaded_file_in(&dir, "../etc").is_none());
        assert!(find_downloaded_file_in(&dir, "missing999").is_none());
        let found = find_downloaded_file_in(&dir, "77001122");
        assert!(found.is_some_and(|(_, name)| name == "77001122.mp4"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
