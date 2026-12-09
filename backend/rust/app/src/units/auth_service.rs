//! Pure Rust port of `api/routes/auth.py` and credential storage from `core/playwright_manager.py`.

#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;
use rand::Rng as _;

const ADMIN_PASSWORD: &str = "admin123";
const COOKIES_FILE: &str = "cookies.json";
const USER_AGENT_FILE: &str = "user_agent.json";
const DEFAULT_USER_AGENT: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1";

static ADMIN_SESSIONS: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

fn sessions() -> &'static Mutex<HashSet<String>> {
    ADMIN_SESSIONS.get_or_init(|| Mutex::new(HashSet::new()))
}

fn generate_token() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut rng = rand::rng();
    let mut out = String::with_capacity(43);
    for _ in 0..43 {
        let idx = rng.random_range(0..ALPHABET.len());
        out.push(ALPHABET[idx] as char);
    }
    out
}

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

fn query_param(uri: &axum::http::Uri, key: &str) -> String {
    let Some(q) = uri.query() else {
        return String::new();
    };
    for pair in q.split('&') {
        let mut it = pair.splitn(2, '=');
        let k = it.next().unwrap_or("");
        let v = it.next().unwrap_or("");
        if k == key {
            return percent_decode(v);
        }
    }
    String::new()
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

fn normalize_same_site(raw: &str) -> Option<String> {
    let mut chars = raw.chars();
    let first = chars.next()?;
    let rest: String = chars.as_str().to_lowercase();
    let cap = format!("{}{rest}", first.to_uppercase());
    if matches!(cap.as_str(), "Strict" | "Lax" | "None") {
        Some(cap)
    } else {
        None
    }
}

/// Parse Cookie-Editor array or `{"http": {"headers": ..., "cookies": ...}}` format.
#[must_use]
pub fn parse_json_credentials(json_creds: &serde_json::Value) -> (Vec<serde_json::Value>, String) {
    let mut cookies = Vec::new();
    let mut user_agent = DEFAULT_USER_AGENT.to_owned();

    if let Some(arr) = json_creds.as_array() {
        for c in arr {
            if let (Some(name), Some(val)) = (
                c.get("name").and_then(|v| v.as_str()),
                c.get("value").map(value_to_string),
            ) {
                let domain = c
                    .get("domain")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or(".tiktok.com");
                let path = c
                    .get("path")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("/");
                let secure = c.get("secure").and_then(|v| v.as_bool()).unwrap_or(true);
                let http_only = c.get("httpOnly").and_then(|v| v.as_bool()).unwrap_or(false);

                let mut map = serde_json::Map::new();
                map.insert(
                    "name".to_owned(),
                    serde_json::Value::String(name.to_owned()),
                );
                map.insert("value".to_owned(), serde_json::Value::String(val));
                map.insert(
                    "domain".to_owned(),
                    serde_json::Value::String(domain.to_owned()),
                );
                map.insert(
                    "path".to_owned(),
                    serde_json::Value::String(path.to_owned()),
                );
                map.insert("secure".to_owned(), serde_json::Value::Bool(secure));
                map.insert("httpOnly".to_owned(), serde_json::Value::Bool(http_only));
                if let Some(ss) = c.get("sameSite").and_then(|v| v.as_str())
                    && let Some(norm) = normalize_same_site(ss)
                {
                    map.insert("sameSite".to_owned(), serde_json::Value::String(norm));
                }
                cookies.push(serde_json::Value::Object(map));
            }
        }
        return (cookies, user_agent);
    }

    if let Some(obj) = json_creds.as_object() {
        let http_data = obj.get("http").and_then(|v| v.as_object());
        let headers = http_data
            .and_then(|h| h.get("headers"))
            .and_then(|v| v.as_object());
        let cookies_dict = http_data
            .and_then(|h| h.get("cookies"))
            .and_then(|v| v.as_object());

        if let Some(ua) = headers
            .and_then(|h| h.get("User-Agent"))
            .and_then(|v| v.as_str())
        {
            user_agent = ua.to_owned();
        }

        if let Some(dict) = cookies_dict.filter(|d| !d.is_empty()) {
            for (name, val) in dict {
                cookies.push(serde_json::json!({
                    "name": name,
                    "value": value_to_string(val),
                    "domain": ".tiktok.com",
                    "path": "/",
                }));
            }
        } else if let Some(cookie_str) = headers
            .and_then(|h| h.get("Cookie"))
            .and_then(|v| v.as_str())
        {
            for part in cookie_str.split(';') {
                let trimmed = part.trim();
                if let Some((name, val)) = trimmed.split_once('=') {
                    cookies.push(serde_json::json!({
                        "name": name.trim(),
                        "value": val.trim(),
                        "domain": ".tiktok.com",
                        "path": "/",
                    }));
                }
            }
        }
    }

    (cookies, user_agent)
}

fn value_to_string(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn save_credentials_at(
    cookies_path: &Path,
    ua_path: &Path,
    cookies: &serde_json::Value,
    user_agent: Option<&str>,
) -> Result<(), String> {
    let serialized = serde_json::to_string_pretty(cookies).map_err(|e| e.to_string())?;
    std::fs::write(cookies_path, serialized).map_err(|e| e.to_string())?;
    if let Some(ua) = user_agent {
        let ua_json = serde_json::to_string(&serde_json::json!({"user_agent": ua}))
            .map_err(|e| e.to_string())?;
        std::fs::write(ua_path, ua_json).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Read `cookies.json` and return `(authenticated, cookie_count)` matching `auth.py:96-119`.
#[must_use]
pub fn read_auth_status_at(cookies_path: &Path) -> (bool, usize) {
    let Ok(meta) = std::fs::metadata(cookies_path) else {
        return (false, 0);
    };
    if meta.len() == 0 {
        return (false, 0);
    }
    let Ok(raw) = std::fs::read_to_string(cookies_path) else {
        return (false, 0);
    };
    match serde_json::from_str::<serde_json::Value>(&raw) {
        Ok(serde_json::Value::Object(map)) => (map.contains_key("sessionid"), map.len()),
        Ok(serde_json::Value::Array(arr)) => {
            let has_session = arr
                .iter()
                .any(|c| c.get("name").and_then(|v| v.as_str()) == Some("sessionid"));
            (has_session, arr.len())
        }
        _ => (false, 0),
    }
}

fn mask_cookies_map(map: &serde_json::Map<String, serde_json::Value>) -> serde_json::Value {
    let mut masked = serde_json::Map::new();
    for (k, v) in map {
        let s = value_to_string(v);
        let masked_val = if k == "sessionid" {
            let chars: Vec<char> = s.chars().collect();
            if chars.len() > 12 {
                let prefix: String = chars[..8].iter().collect();
                let suffix: String = chars[chars.len() - 4..].iter().collect();
                format!("{prefix}...{suffix}")
            } else {
                "***".to_owned()
            }
        } else {
            let chars: Vec<char> = s.chars().collect();
            if chars.len() > 20 {
                let prefix: String = chars[..20].iter().collect();
                format!("{prefix}...")
            } else {
                s
            }
        };
        masked.insert(k.clone(), serde_json::Value::String(masked_val));
    }
    serde_json::json!({
        "cookies": masked,
        "raw_count": map.len(),
    })
}

async fn read_json_body(req: Request) -> Result<serde_json::Value, Response> {
    let body_bytes = to_bytes(req.into_body(), 2 * 1024 * 1024)
        .await
        .map_err(|_| {
            json_response(
                StatusCode::BAD_REQUEST,
                &serde_json::json!({"detail": "Invalid request body"}),
            )
        })?;
    serde_json::from_slice(&body_bytes).map_err(|e| {
        json_response(
            StatusCode::UNPROCESSABLE_ENTITY,
            &serde_json::json!({"detail": format!("Invalid JSON: {e}")}),
        )
    })
}

/// Handle all `/api/auth/*` routes wired from `rust/app`.
pub async fn handle(route: &str, _params: HashMap<String, String>, req: Request) -> Response {
    let cookies_path = Path::new(COOKIES_FILE);
    let ua_path = Path::new(USER_AGENT_FILE);

    match route {
        "GET /api/auth/status" => {
            let (authed, count) = read_auth_status_at(cookies_path);
            json_response(
                StatusCode::OK,
                &serde_json::json!({
                    "authenticated": authed,
                    "cookie_count": count,
                }),
            )
        }
        "POST /api/auth/logout" => {
            if cookies_path.exists() {
                let _ = std::fs::remove_file(cookies_path);
            }
            json_response(
                StatusCode::OK,
                &serde_json::json!({"status": "success", "message": "Logged out"}),
            )
        }
        "POST /api/auth/credentials" => {
            let payload = match read_json_body(req).await {
                Ok(v) => v,
                Err(resp) => return resp,
            };
            let creds = payload
                .get("credentials")
                .unwrap_or(&serde_json::Value::Null);
            let (cookies, ua) = parse_json_credentials(creds);
            if cookies.is_empty() {
                // Parity with auth.py:81-93 where HTTPException(400) is caught by except Exception -> 500
                return json_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    &serde_json::json!({"detail": "400: No cookies found in credentials"}),
                );
            }
            let count = cookies.len();
            if let Err(e) = save_credentials_at(
                cookies_path,
                ua_path,
                &serde_json::Value::Array(cookies),
                Some(&ua),
            ) {
                return json_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    &serde_json::json!({"detail": e}),
                );
            }
            json_response(
                StatusCode::OK,
                &serde_json::json!({
                    "status": "success",
                    "message": format!("Saved {count} cookies"),
                    "cookie_count": count,
                }),
            )
        }
        "POST /api/auth/admin-login" => {
            let payload = match read_json_body(req).await {
                Ok(v) => v,
                Err(resp) => return resp,
            };
            let password = payload
                .get("password")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if password == ADMIN_PASSWORD {
                let token = generate_token();
                if let Ok(mut guard) = sessions().lock() {
                    guard.insert(token.clone());
                }
                return json_response(
                    StatusCode::OK,
                    &serde_json::json!({"status": "success", "token": token}),
                );
            }
            json_response(
                StatusCode::UNAUTHORIZED,
                &serde_json::json!({"detail": "Invalid password"}),
            )
        }
        "GET /api/auth/admin-check" => {
            let token = query_param(req.uri(), "token");
            let valid = sessions()
                .lock()
                .map(|g| g.contains(&token))
                .unwrap_or(false);
            json_response(StatusCode::OK, &serde_json::json!({"valid": valid}))
        }
        "POST /api/auth/admin-update-cookies" => {
            let token = query_param(req.uri(), "token");
            let valid = sessions()
                .lock()
                .map(|g| g.contains(&token))
                .unwrap_or(false);
            if !valid {
                return json_response(
                    StatusCode::UNAUTHORIZED,
                    &serde_json::json!({"detail": "Unauthorized"}),
                );
            }
            let payload = match read_json_body(req).await {
                Ok(v) => v,
                Err(resp) => return resp,
            };
            let Some(raw_cookies) = payload.get("cookies") else {
                return json_response(
                    StatusCode::BAD_REQUEST,
                    &serde_json::json!({"detail": "Invalid cookies format"}),
                );
            };
            let mut normalized = raw_cookies.clone();
            if let Some(arr) = raw_cookies.as_array()
                && let Some(first) = arr.first()
                && first.is_object()
                && first.get("domain").is_none()
            {
                let mut dict = serde_json::Map::new();
                for c in arr {
                    if let (Some(n), Some(v)) =
                        (c.get("name").and_then(|x| x.as_str()), c.get("value"))
                    {
                        dict.insert(n.to_owned(), v.clone());
                    }
                }
                normalized = serde_json::Value::Object(dict);
            }
            let (has_session, count) = match &normalized {
                serde_json::Value::Object(m) => (m.contains_key("sessionid"), m.len()),
                serde_json::Value::Array(a) => (
                    a.iter()
                        .any(|c| c.get("name").and_then(|v| v.as_str()) == Some("sessionid")),
                    a.len(),
                ),
                _ => {
                    return json_response(
                        StatusCode::BAD_REQUEST,
                        &serde_json::json!({"detail": "Invalid cookies format"}),
                    );
                }
            };
            if !has_session {
                return json_response(
                    StatusCode::BAD_REQUEST,
                    &serde_json::json!({"detail": "Missing 'sessionid' cookie - this is required"}),
                );
            }
            if let Err(e) = save_credentials_at(cookies_path, ua_path, &normalized, None) {
                return json_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    &serde_json::json!({"detail": e}),
                );
            }
            json_response(
                StatusCode::OK,
                &serde_json::json!({
                    "status": "success",
                    "message": format!("Saved {count} cookies"),
                    "cookie_count": count,
                }),
            )
        }
        "GET /api/auth/admin-get-cookies" => {
            let token = query_param(req.uri(), "token");
            let valid = sessions()
                .lock()
                .map(|g| g.contains(&token))
                .unwrap_or(false);
            if !valid {
                return json_response(
                    StatusCode::UNAUTHORIZED,
                    &serde_json::json!({"detail": "Unauthorized"}),
                );
            }
            if let Ok(raw) = std::fs::read_to_string(cookies_path)
                && let Ok(serde_json::Value::Object(map)) =
                    serde_json::from_str::<serde_json::Value>(&raw)
            {
                return json_response(StatusCode::OK, &mask_cookies_map(&map));
            }
            json_response(
                StatusCode::OK,
                &serde_json::json!({"cookies": {}, "raw_count": 0}),
            )
        }
        "POST /api/auth/login" | "POST /api/auth/browser-login" => json_response(
            StatusCode::OK,
            &serde_json::json!({
                "status": "error",
                "message": "Headless browser login disabled in Rust mode; use Cookie-Editor or /admin to upload cookies",
                "cookie_count": 0,
            }),
        ),
        "POST /api/auth/start-vnc" | "GET /api/auth/check-vnc" | "POST /api/auth/stop-vnc" => {
            json_response(
                StatusCode::OK,
                &serde_json::json!({
                    "status": "stopped",
                    "message": "VNC browser login disabled in Rust mode; use /admin to upload cookies",
                }),
            )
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
    fn parse_cookie_editor_array_and_http_dict() {
        let arr = serde_json::json!([
            {"name": "sessionid", "value": "abc123", "sameSite": "lax"}
        ]);
        let (parsed, _) = parse_json_credentials(&arr);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0]["name"], "sessionid");
        assert_eq!(parsed[0]["sameSite"], "Lax");

        let obj = serde_json::json!({
            "http": {
                "headers": {"User-Agent": "CustomUA/1.0", "Cookie": "ttwid=111; sessionid=222"}
            }
        });
        let (parsed_obj, ua) = parse_json_credentials(&obj);
        assert_eq!(ua, "CustomUA/1.0");
        assert_eq!(parsed_obj.len(), 2);
    }

    #[test]
    fn auth_status_reads_both_list_and_dict() {
        let dir = std::env::temp_dir().join(format!("kv_tiktok_auth_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let ck = dir.join("cookies.json");
        let ua = dir.join("ua.json");

        assert_eq!(read_auth_status_at(&ck), (false, 0));

        let _ = save_credentials_at(
            &ck,
            &ua,
            &serde_json::json!([{"name": "sessionid", "value": "123456789012345"}]),
            None,
        );
        assert_eq!(read_auth_status_at(&ck), (true, 1));

        let _ = save_credentials_at(
            &ck,
            &ua,
            &serde_json::json!({"sessionid": "123456789012345", "ttwid": "xyz"}),
            None,
        );
        assert_eq!(read_auth_status_at(&ck), (true, 2));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mask_cookies_masks_sessionid_and_long_values() {
        let mut map = serde_json::Map::new();
        map.insert(
            "sessionid".to_owned(),
            serde_json::Value::String("1234567890abcdef".to_owned()),
        );
        map.insert(
            "short".to_owned(),
            serde_json::Value::String("ok".to_owned()),
        );
        let out = mask_cookies_map(&map);
        assert_eq!(out["cookies"]["sessionid"], "12345678...cdef");
        assert_eq!(out["cookies"]["short"], "ok");
        assert_eq!(out["raw_count"], 2);
    }
}
