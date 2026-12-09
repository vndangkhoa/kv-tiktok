//! Glue from the front door to `feed-rs` and `crate::tiktok_client`.

use std::collections::HashMap;
use std::path::Path;

use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use futures_util::TryStreamExt as _;

use kv_http::reqwest;

use super::{download_service, spa_service, tiktok_client};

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

fn serve_mp4_file(
    req_headers: &HeaderMap,
    file_path: &Path,
    url: &str,
    download: bool,
) -> Response {
    let Ok(bytes) = std::fs::read(file_path) else {
        return json_response(
            StatusCode::NOT_FOUND,
            &serde_json::json!({"detail": "Cached video unavailable"}),
        );
    };
    let size = bytes.len();
    let range_hdr = req_headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .map(str::trim);

    let (status, slice_start, slice_end, content_range) = if let Some(r) = range_hdr
        && let Some(spec) = r.strip_prefix("bytes=")
        && let Some((s_str, e_str)) = spec.split_once('-')
    {
        let start = s_str.parse::<usize>().unwrap_or(0);
        let end = if e_str.is_empty() {
            size.saturating_sub(1)
        } else {
            e_str
                .parse::<usize>()
                .unwrap_or(size.saturating_sub(1))
                .min(size.saturating_sub(1))
        };
        if start < size && end >= start {
            (
                StatusCode::PARTIAL_CONTENT,
                start,
                end,
                Some(format!("bytes {start}-{end}/{size}")),
            )
        } else {
            (StatusCode::OK, 0, size.saturating_sub(1), None)
        }
    } else {
        (StatusCode::OK, 0, size.saturating_sub(1), None)
    };

    let body_bytes = if size == 0 {
        Vec::new()
    } else {
        bytes[slice_start..=slice_end].to_vec()
    };
    let content_len = body_bytes.len();
    let mut resp = Response::new(Body::from(body_bytes));
    *resp.status_mut() = status;
    let h = resp.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("video/mp4"));
    h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=3600"),
    );
    if let Ok(len_val) = HeaderValue::from_str(&content_len.to_string()) {
        h.insert(header::CONTENT_LENGTH, len_val);
    }
    if let Some(cr) = content_range
        && let Ok(cr_val) = HeaderValue::from_str(&cr)
    {
        h.insert(header::CONTENT_RANGE, cr_val);
    }
    if download {
        let vid = feed_rs::port::extract_video_id(url);
        if let Ok(cd_val) = HeaderValue::from_str(&format!("attachment; filename=\"{vid}.mp4\"")) {
            h.insert(header::CONTENT_DISPOSITION, cd_val);
        }
    }
    resp
}

/// Handle `/api/feed/*`, `/api/download/*`, `/health`, and SPA fallback routes.
pub async fn handle(route: &str, params: HashMap<String, String>, req: Request) -> Response {
    if route == "POST /api/download" || route.starts_with("GET /api/download/") {
        return download_service::handle(route, params, req).await;
    }
    if route == "GET /health" || route == "*" {
        return spa_service::handle(route, params, req).await;
    }
    match route {
        "GET /api/feed" => {
            let q = query_params(req.uri());
            let fast = q.get("fast").is_some_and(|v| v == "true" || v == "1");
            let limit = if fast { 10 } else { 20 };
            let creds = tiktok_client::load_stored_cookie_header();
            let (ck, ua) = match creds.as_ref() {
                Some((c, u)) => (Some(c.as_str()), Some(u.as_str())),
                None => (None, None),
            };
            let videos = tiktok_client::fetch_feed(ck, ua, limit).await;
            json_response(StatusCode::OK, &serde_json::Value::Array(videos))
        }
        "POST /api/feed" => {
            let mut ck_opt: Option<String> = None;
            let mut ua_opt: Option<String> = None;
            if let Ok(bytes) = to_bytes(req.into_body(), 1024 * 1024).await
                && let Ok(v) = serde_json::from_slice::<serde_json::Value>(&bytes)
                && let Some(creds) = v.get("credentials")
            {
                ck_opt = tiktok_client::cookie_header_from_value(creds);
            }
            if ck_opt.is_none()
                && let Some((c, u)) = tiktok_client::load_stored_cookie_header()
            {
                ck_opt = Some(c);
                ua_opt = Some(u);
            }
            let videos = tiktok_client::fetch_feed(ck_opt.as_deref(), ua_opt.as_deref(), 20).await;
            json_response(StatusCode::OK, &serde_json::Value::Array(videos))
        }
        "GET /api/feed/cache-stats" => {
            let stats = feed_rs::port::get_cache_stats()
                .unwrap_or_else(|_| serde_json::json!({"files": 0, "size_mb": 0.0}));
            json_response(StatusCode::OK, &stats)
        }
        "DELETE /api/feed/cache" => {
            let _ = feed_rs::port::clear_cache();
            json_response(StatusCode::OK, &serde_json::json!({"status": "cleared"}))
        }
        "GET /api/feed/proxy" => {
            let q = query_params(req.uri());
            let req_headers = req.headers().clone();
            let Some(url) = q.get("url").filter(|s| !s.is_empty()).cloned() else {
                return json_response(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    &serde_json::json!({"detail": "Missing url parameter"}),
                );
            };
            let download = q.get("download").is_some_and(|v| v == "true" || v == "1");
            let cdn_url = q.get("cdn_url").filter(|s| !s.is_empty()).cloned();
            let cache_key_url = cdn_url.as_deref().unwrap_or(&url);

            if let Ok(Some(cached)) = feed_rs::port::get_cached_path(cache_key_url.to_owned()) {
                return serve_mp4_file(&req_headers, Path::new(&cached), &url, download);
            }

            let creds = tiktok_client::load_stored_cookie_header();
            let (ck, ua) = match creds.as_ref() {
                Some((c, u)) => (Some(c.as_str()), Some(u.as_str())),
                None => (None, None),
            };
            match tiktok_client::download_video_bytes(&url, cdn_url.as_deref(), ck, ua).await {
                Ok(bytes) => match feed_rs::port::save_bytes_to_cache(cache_key_url, &bytes) {
                    Ok(path) => serve_mp4_file(&req_headers, &path, &url, download),
                    Err(e) => json_response(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        &serde_json::json!({"detail": e}),
                    ),
                },
                Err(e) => json_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    &serde_json::json!({"detail": format!("Could not download video: {e}")}),
                ),
            }
        }
        "GET /api/feed/thin-proxy" => {
            let q = query_params(req.uri());
            let Some(cdn_url) = q.get("cdn_url").filter(|s| !s.is_empty()).cloned() else {
                return json_response(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    &serde_json::json!({"detail": "Missing cdn_url parameter"}),
                );
            };
            let creds = tiktok_client::load_stored_cookie_header();
            let mut rb = tiktok_client::http_client()
                .get(&cdn_url)
                .header(
                    reqwest::header::REFERER,
                    HeaderValue::from_static("https://www.tiktok.com/"),
                )
                .header(
                    reqwest::header::ORIGIN,
                    HeaderValue::from_static("https://www.tiktok.com"),
                )
                .header(reqwest::header::RANGE, HeaderValue::from_static("bytes=0-"));
            if let Some((ck, ua)) = creds {
                rb = rb
                    .header(reqwest::header::COOKIE, ck)
                    .header(reqwest::header::USER_AGENT, ua);
            }
            match rb.send().await {
                Ok(upstream) => {
                    let status =
                        StatusCode::from_u16(upstream.status().as_u16()).unwrap_or(StatusCode::OK);
                    let ct = upstream
                        .headers()
                        .get(reqwest::header::CONTENT_TYPE)
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("video/mp4")
                        .to_owned();
                    let cl = upstream
                        .headers()
                        .get(reqwest::header::CONTENT_LENGTH)
                        .and_then(|v| v.to_str().ok())
                        .map(ToOwned::to_owned);
                    let cr = upstream
                        .headers()
                        .get(reqwest::header::CONTENT_RANGE)
                        .and_then(|v| v.to_str().ok())
                        .map(ToOwned::to_owned);
                    let stream = upstream
                        .bytes_stream()
                        .map_err(|e| std::io::Error::other(e.to_string()));
                    let mut resp = Response::new(Body::from_stream(stream));
                    *resp.status_mut() = status;
                    let h = resp.headers_mut();
                    h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
                    h.insert(
                        header::CACHE_CONTROL,
                        HeaderValue::from_static("public, max-age=3600"),
                    );
                    if let Ok(v) = HeaderValue::from_str(&ct) {
                        h.insert(header::CONTENT_TYPE, v);
                    }
                    if let Some(len) = cl
                        && let Ok(v) = HeaderValue::from_str(&len)
                    {
                        h.insert(header::CONTENT_LENGTH, v);
                    }
                    if let Some(rng) = cr
                        && let Ok(v) = HeaderValue::from_str(&rng)
                    {
                        h.insert(header::CONTENT_RANGE, v);
                    }
                    resp
                }
                Err(e) => json_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    &serde_json::json!({"detail": format!("Thin proxy failed: {e}")}),
                ),
            }
        }
        _ => json_response(
            StatusCode::NOT_FOUND,
            &serde_json::json!({"detail": "Not Found"}),
        ),
    }
}
