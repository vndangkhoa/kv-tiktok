//! Pure Rust TikTok & TikWM HTTP client replacing Playwright / Crawl4AI / yt-dlp (`ADR-003`).

#![forbid(unsafe_code)]

use std::collections::HashSet;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

use kv_http::reqwest;
use kv_http::reqwest::header::{
    ACCEPT, ACCEPT_LANGUAGE, COOKIE, HeaderMap, HeaderValue, ORIGIN, REFERER, USER_AGENT,
};

const DEFAULT_DESKTOP_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36";

static HTTP_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

/// Shared `reqwest` client with rustls TLS and sensible timeouts.
pub fn http_client() -> &'static reqwest::Client {
    HTTP_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .redirect(reqwest::redirect::Policy::limited(8))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
}

/// Load stored cookies as `(cookie_header, user_agent)` from `cookies.json` & `user_agent.json`.
#[must_use]
pub fn load_stored_cookie_header() -> Option<(String, String)> {
    let cookies_path = Path::new("cookies.json");
    if !cookies_path.exists() {
        return None;
    }
    let raw = std::fs::read_to_string(cookies_path).ok()?;
    let val: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let cookie_str = cookie_header_from_value(&val)?;
    if cookie_str.is_empty() {
        return None;
    }
    let ua = load_stored_user_agent();
    Some((cookie_str, ua))
}

/// Build `"name=value; ..."` header string from either array or object cookie JSON.
#[must_use]
pub fn cookie_header_from_value(val: &serde_json::Value) -> Option<String> {
    let mut parts = Vec::new();
    match val {
        serde_json::Value::Array(arr) => {
            for item in arr {
                if let (Some(n), Some(v)) =
                    (item.get("name").and_then(|x| x.as_str()), item.get("value"))
                {
                    let vs = match v {
                        serde_json::Value::String(s) => s.clone(),
                        other => other.to_string(),
                    };
                    parts.push(format!("{n}={vs}"));
                }
            }
        }
        serde_json::Value::Object(map) => {
            if let Some(http_obj) = map.get("http").and_then(|x| x.as_object()) {
                if let Some(cdict) = http_obj.get("cookies").and_then(|x| x.as_object()) {
                    for (n, v) in cdict {
                        let vs = match v {
                            serde_json::Value::String(s) => s.clone(),
                            other => other.to_string(),
                        };
                        parts.push(format!("{n}={vs}"));
                    }
                }
            } else {
                for (n, v) in map {
                    let vs = match v {
                        serde_json::Value::String(s) => s.clone(),
                        other => other.to_string(),
                    };
                    parts.push(format!("{n}={vs}"));
                }
            }
        }
        _ => return None,
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("; "))
    }
}

fn load_stored_user_agent() -> String {
    let ua_path = Path::new("user_agent.json");
    if let Ok(raw) = std::fs::read_to_string(ua_path)
        && let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw)
        && let Some(ua) = val.get("user_agent").and_then(|v| v.as_str())
        && !ua.trim().is_empty()
    {
        return ua.to_owned();
    }
    DEFAULT_DESKTOP_UA.to_owned()
}

fn tiktok_headers(cookie_header: Option<&str>, ua: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    if let Ok(v) = HeaderValue::from_str(ua) {
        headers.insert(USER_AGENT, v);
    } else {
        headers.insert(USER_AGENT, HeaderValue::from_static(DEFAULT_DESKTOP_UA));
    }
    headers.insert(REFERER, HeaderValue::from_static("https://www.tiktok.com/"));
    headers.insert(ORIGIN, HeaderValue::from_static("https://www.tiktok.com"));
    headers.insert(
        ACCEPT,
        HeaderValue::from_static("application/json, text/plain, */*"),
    );
    headers.insert(
        ACCEPT_LANGUAGE,
        HeaderValue::from_static("vi-VN,vi;q=0.9,en-US;q=0.8"),
    );
    if let Some(ck) = cookie_header
        && !ck.is_empty()
        && let Ok(v) = HeaderValue::from_str(ck)
    {
        headers.insert(COOKIE, v);
    }
    headers
}

/// Normalize a TikTok item JSON object into the exact frontend `Video` shape.
#[must_use]
pub fn extract_video_data(item: &serde_json::Value) -> Option<serde_json::Value> {
    let obj = item.as_object()?;
    let video_id = obj
        .get("id")
        .or_else(|| obj.get("aweme_id"))
        .and_then(|v| match v {
            serde_json::Value::String(s) => Some(s.clone()),
            serde_json::Value::Number(n) => Some(n.to_string()),
            _ => None,
        })?;
    if video_id.is_empty() {
        return None;
    }

    let author_obj = obj.get("author").and_then(|v| v.as_object());
    let author = author_obj
        .and_then(|a| a.get("uniqueId").or_else(|| a.get("unique_id")))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("unknown")
        .to_owned();

    let desc = obj
        .get("desc")
        .or_else(|| obj.get("description"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let description: String = if desc.is_empty() {
        format!("Video by @{author}")
    } else {
        desc.chars().take(200).collect()
    };

    let video_obj = obj.get("video").and_then(|v| v.as_object());
    let thumbnail = video_obj.and_then(|vo| {
        vo.get("cover")
            .or_else(|| vo.get("dynamicCover"))
            .or_else(|| vo.get("originCover"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
    });
    let cdn_url = video_obj.and_then(|vo| {
        vo.get("playAddr")
            .or_else(|| vo.get("downloadAddr"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
    });

    let stats = obj
        .get("stats")
        .or_else(|| obj.get("statistics"))
        .and_then(|v| v.as_object());
    let views = stats
        .and_then(|s| s.get("playCount").or_else(|| s.get("play_count")))
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let likes = stats
        .and_then(|s| s.get("diggCount").or_else(|| s.get("digg_count")))
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let comments = stats
        .and_then(|s| s.get("commentCount").or_else(|| s.get("comment_count")))
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let shares = stats
        .and_then(|s| s.get("shareCount").or_else(|| s.get("share_count")))
        .and_then(|v| v.as_u64())
        .unwrap_or(0);

    let has_product = obj.get("products").is_some_and(|v| !v.is_null())
        || obj.get("commerce_info").is_some_and(|v| !v.is_null())
        || obj.get("poi_info").is_some_and(|v| !v.is_null());

    let mut out = serde_json::Map::new();
    out.insert("id".to_owned(), serde_json::Value::String(video_id.clone()));
    out.insert(
        "url".to_owned(),
        serde_json::Value::String(format!("https://www.tiktok.com/@{author}/video/{video_id}")),
    );
    out.insert("author".to_owned(), serde_json::Value::String(author));
    out.insert(
        "description".to_owned(),
        serde_json::Value::String(description),
    );
    if let Some(t) = thumbnail {
        out.insert("thumbnail".to_owned(), serde_json::Value::String(t));
    }
    if let Some(c) = cdn_url {
        out.insert("cdn_url".to_owned(), serde_json::Value::String(c));
    }
    if views > 0 {
        out.insert("views".to_owned(), serde_json::json!(views));
    }
    if likes > 0 {
        out.insert("likes".to_owned(), serde_json::json!(likes));
    }
    if comments > 0 {
        out.insert("comments".to_owned(), serde_json::json!(comments));
    }
    if shares > 0 {
        out.insert("shares".to_owned(), serde_json::json!(shares));
    }
    if has_product {
        out.insert("has_product".to_owned(), serde_json::Value::Bool(true));
    }
    Some(serde_json::Value::Object(out))
}

/// Normalize a TikWM feed/video item into the frontend `Video` shape.
#[must_use]
pub fn extract_tikwm_video(item: &serde_json::Value) -> Option<serde_json::Value> {
    let obj = item.as_object()?;
    let video_id = obj
        .get("video_id")
        .or_else(|| obj.get("aweme_id"))
        .or_else(|| obj.get("id"))
        .and_then(|v| match v {
            serde_json::Value::String(s) => Some(s.clone()),
            serde_json::Value::Number(n) => Some(n.to_string()),
            _ => None,
        })?;
    if video_id.is_empty() {
        return None;
    }

    let author_obj = obj.get("author").and_then(|v| v.as_object());
    let author = author_obj
        .and_then(|a| a.get("unique_id").or_else(|| a.get("nickname")))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("tiktok")
        .to_owned();

    let desc = obj
        .get("title")
        .or_else(|| obj.get("desc"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let description: String = if desc.is_empty() {
        format!("Video by @{author}")
    } else {
        desc.chars().take(200).collect()
    };

    let thumbnail = obj
        .get("cover")
        .or_else(|| obj.get("origin_cover"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let cdn_url = obj
        .get("play")
        .or_else(|| obj.get("wmplay"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    let views = obj.get("play_count").and_then(|v| v.as_u64()).unwrap_or(0);
    let likes = obj.get("digg_count").and_then(|v| v.as_u64()).unwrap_or(0);
    let comments = obj
        .get("comment_count")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let shares = obj.get("share_count").and_then(|v| v.as_u64()).unwrap_or(0);

    let mut out = serde_json::Map::new();
    out.insert("id".to_owned(), serde_json::Value::String(video_id.clone()));
    out.insert(
        "url".to_owned(),
        serde_json::Value::String(format!("https://www.tiktok.com/@{author}/video/{video_id}")),
    );
    out.insert("author".to_owned(), serde_json::Value::String(author));
    out.insert(
        "description".to_owned(),
        serde_json::Value::String(description),
    );
    if let Some(t) = thumbnail {
        out.insert("thumbnail".to_owned(), serde_json::Value::String(t));
    }
    if let Some(c) = cdn_url {
        out.insert("cdn_url".to_owned(), serde_json::Value::String(c));
    }
    if views > 0 {
        out.insert("views".to_owned(), serde_json::json!(views));
    }
    if likes > 0 {
        out.insert("likes".to_owned(), serde_json::json!(likes));
    }
    if comments > 0 {
        out.insert("comments".to_owned(), serde_json::json!(comments));
    }
    if shares > 0 {
        out.insert("shares".to_owned(), serde_json::json!(shares));
    }
    Some(serde_json::Value::Object(out))
}

/// Fetch `UserProfile` for `username`, falling back to minimal `{username, verified: false}`.
pub async fn fetch_user_profile(
    username: &str,
    cookie_header: &str,
    ua: &str,
) -> serde_json::Value {
    let clean = username.trim_start_matches('@');
    let url = format!("https://www.tiktok.com/api/user/detail/?uniqueId={clean}");
    let headers = tiktok_headers(Some(cookie_header), ua);
    if let Ok(resp) = http_client().get(&url).headers(headers).send().await
        && resp.status().is_success()
        && let Ok(data) = resp.json::<serde_json::Value>().await
    {
        let user_info = data.get("userInfo");
        let user = user_info.and_then(|ui| ui.get("user"));
        let stats = user_info.and_then(|ui| ui.get("stats"));
        if let Some(u) = user.and_then(|v| v.as_object()) {
            return serde_json::json!({
                "username": clean,
                "nickname": u.get("nickname").and_then(|v| v.as_str()),
                "avatar": u.get("avatarLarger").or_else(|| u.get("avatarMedium")).and_then(|v| v.as_str()),
                "bio": u.get("signature").and_then(|v| v.as_str()),
                "followers": stats.and_then(|s| s.get("followerCount")).and_then(|v| v.as_u64()),
                "following": stats.and_then(|s| s.get("followingCount")).and_then(|v| v.as_u64()),
                "likes": stats.and_then(|s| s.get("heartCount")).and_then(|v| v.as_u64()),
                "verified": u.get("verified").and_then(|v| v.as_bool()).unwrap_or(false),
            });
        }
    }
    serde_json::json!({
        "username": clean,
        "nickname": null,
        "avatar": null,
        "bio": null,
        "followers": null,
        "following": null,
        "likes": null,
        "verified": false,
    })
}

/// Fetch videos for `@username` via TikTok API with TikWM fallback.
pub async fn fetch_user_videos(
    username: &str,
    cookie_header: &str,
    ua: &str,
    limit: usize,
) -> Vec<serde_json::Value> {
    let clean = username.trim_start_matches('@');
    let headers = tiktok_headers(Some(cookie_header), ua);

    // Try TikTok user detail -> secUid -> item_list
    let detail_url = format!("https://www.tiktok.com/api/user/detail/?uniqueId={clean}");
    if let Ok(resp) = http_client()
        .get(&detail_url)
        .headers(headers.clone())
        .send()
        .await
        && resp.status().is_success()
        && let Ok(data) = resp.json::<serde_json::Value>().await
        && let Some(sec_uid) = data
            .get("userInfo")
            .and_then(|u| u.get("user"))
            .and_then(|u| u.get("secUid"))
            .and_then(|v| v.as_str())
    {
        let list_url = format!(
            "https://www.tiktok.com/api/post/item_list/?secUid={sec_uid}&count={}&cursor=0",
            limit.min(35)
        );
        if let Ok(r2) = http_client().get(&list_url).headers(headers).send().await
            && r2.status().is_success()
            && let Ok(j2) = r2.json::<serde_json::Value>().await
            && let Some(arr) = j2
                .get("itemList")
                .or_else(|| j2.get("aweme_list"))
                .and_then(|v| v.as_array())
        {
            let videos: Vec<serde_json::Value> = arr
                .iter()
                .take(limit)
                .filter_map(extract_video_data)
                .collect();
            if !videos.is_empty() {
                return videos;
            }
        }
    }

    // Fallback: TikWM user posts
    let tikwm_url = format!(
        "https://www.tikwm.com/api/user/posts?unique_id={clean}&count={}",
        limit.min(35)
    );
    if let Ok(r) = http_client()
        .get(&tikwm_url)
        .header(USER_AGENT, DEFAULT_DESKTOP_UA)
        .send()
        .await
        && r.status().is_success()
        && let Ok(j) = r.json::<serde_json::Value>().await
        && let Some(arr) = j
            .get("data")
            .and_then(|d| d.get("videos"))
            .and_then(|v| v.as_array())
    {
        return arr
            .iter()
            .take(limit)
            .filter_map(extract_tikwm_video)
            .collect();
    }

    Vec::new()
}

/// Fetch live feed videos from TikWM + TikTok Explore, deduplicated by video ID.
pub async fn fetch_feed(
    cookie_header: Option<&str>,
    ua: Option<&str>,
    limit: usize,
) -> Vec<serde_json::Value> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    if let Ok(r) = http_client()
        .get("https://www.tikwm.com/api/feed/list?region=VN&count=15")
        .header(USER_AGENT, DEFAULT_DESKTOP_UA)
        .send()
        .await
        && r.status().is_success()
        && let Ok(j) = r.json::<serde_json::Value>().await
        && let Some(arr) = j.get("data").and_then(|v| v.as_array())
    {
        for item in arr {
            if let Some(v) = extract_tikwm_video(item)
                && let Some(id) = v.get("id").and_then(|x| x.as_str())
                && seen.insert(id.to_owned())
            {
                out.push(v);
            }
        }
    }

    let headers = tiktok_headers(cookie_header, ua.unwrap_or(DEFAULT_DESKTOP_UA));
    let explore_url = "https://www.tiktok.com/api/explore/item_list/?aid=1988&app_name=tiktok_web&device_platform=web_pc&channel=tiktok_web&count=12&categoryType=120&from_page=explore&video_encoding=mp4&region=VN";
    if let Ok(r) = http_client().get(explore_url).headers(headers).send().await
        && r.status().is_success()
        && let Ok(j) = r.json::<serde_json::Value>().await
        && let Some(arr) = j.get("itemList").and_then(|v| v.as_array())
    {
        for item in arr {
            if let Some(v) = extract_video_data(item)
                && let Some(id) = v.get("id").and_then(|x| x.as_str())
                && seen.insert(id.to_owned())
            {
                out.push(v);
            }
        }
    }

    out.truncate(limit);
    out
}

/// Search TikTok videos by keyword with Explore/TikWM keyword fallback.
pub async fn search_videos(
    query: &str,
    cookie_header: &str,
    ua: &str,
    limit: usize,
    cursor: usize,
) -> (Vec<serde_json::Value>, &'static str) {
    let headers = tiktok_headers(Some(cookie_header), ua);
    let url = format!(
        "https://www.tiktok.com/api/search/general/full/?keyword={}&offset={cursor}&search_source=normal_search&is_filter_search=0",
        percent_encode_query(query)
    );
    if let Ok(r) = http_client().get(&url).headers(headers).send().await
        && r.status().is_success()
        && let Ok(j) = r.json::<serde_json::Value>().await
    {
        let arr = j
            .get("data")
            .or_else(|| j.get("itemList"))
            .or_else(|| j.get("item_list"))
            .and_then(|v| v.as_array());
        if let Some(items) = arr {
            let mut found = Vec::new();
            for entry in items.iter().take(limit) {
                let target = entry.get("item").unwrap_or(entry);
                if let Some(v) = extract_video_data(target) {
                    found.push(v);
                }
            }
            if !found.is_empty() {
                return (found, "api");
            }
        }
    }

    // Fallback: keyword match across live feed pool
    let tokens: Vec<String> = query
        .to_lowercase()
        .split_whitespace()
        .map(ToOwned::to_owned)
        .collect();
    let pool = fetch_feed(Some(cookie_header), Some(ua), 30).await;
    let mut matched: Vec<serde_json::Value> = pool
        .iter()
        .filter(|v| {
            let hay = format!(
                "{} {}",
                v.get("author").and_then(|x| x.as_str()).unwrap_or(""),
                v.get("description").and_then(|x| x.as_str()).unwrap_or("")
            )
            .to_lowercase();
            tokens.iter().any(|t| hay.contains(t))
        })
        .cloned()
        .collect();
    if matched.is_empty() {
        matched = pool;
    }
    matched.truncate(limit);
    (matched, "api-fallback")
}

/// Resolve and download MP4 bytes from CDN URL or TikWM resolution fallback.
pub async fn download_video_bytes(
    url: &str,
    cdn_url: Option<&str>,
    cookie_header: Option<&str>,
    ua: Option<&str>,
) -> Result<Vec<u8>, String> {
    let headers = tiktok_headers(cookie_header, ua.unwrap_or(DEFAULT_DESKTOP_UA));

    if let Some(cdn) = cdn_url
        && !cdn.is_empty()
        && let Ok(resp) = http_client().get(cdn).headers(headers.clone()).send().await
        && resp.status().is_success()
    {
        let ct = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if !ct.contains("json")
            && !ct.contains("html")
            && let Ok(bytes) = resp.bytes().await
            && bytes.len() > 1024
        {
            return Ok(bytes.to_vec());
        }
    }

    // Resolve via TikWM API
    let tikwm = format!(
        "https://www.tikwm.com/api/?url={}",
        percent_encode_query(url)
    );
    let meta = http_client()
        .get(&tikwm)
        .header(USER_AGENT, DEFAULT_DESKTOP_UA)
        .send()
        .await
        .map_err(|e| format!("TikWM request failed: {e}"))?
        .json::<serde_json::Value>()
        .await
        .map_err(|e| format!("TikWM parse failed: {e}"))?;

    let play_url = meta
        .get("data")
        .and_then(|d| {
            d.get("play")
                .or_else(|| d.get("wmplay"))
                .or_else(|| d.get("hdplay"))
        })
        .and_then(|v| v.as_str())
        .ok_or_else(|| "No playable video URL resolved".to_owned())?;

    let vid_resp = http_client()
        .get(play_url)
        .header(USER_AGENT, DEFAULT_DESKTOP_UA)
        .send()
        .await
        .map_err(|e| format!("Video fetch failed: {e}"))?;
    if !vid_resp.status().is_success() {
        return Err(format!("Video HTTP {}", vid_resp.status()));
    }
    let bytes = vid_resp
        .bytes()
        .await
        .map_err(|e| format!("Video read failed: {e}"))?;
    if bytes.is_empty() {
        return Err("Empty video bytes".to_owned());
    }
    Ok(bytes.to_vec())
}

fn percent_encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(*b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_video_data_normalizes_tiktok_item() {
        let raw = serde_json::json!({
            "id": "7700112233",
            "desc": "Hello Q20",
            "author": {"uniqueId": "ciin_rubi"},
            "video": {"cover": "https://img/cover.jpg", "playAddr": "https://cdn/v.mp4"},
            "stats": {"playCount": 1000, "diggCount": 50, "commentCount": 3, "shareCount": 2}
        });
        let v = extract_video_data(&raw);
        assert!(v.is_some());
        let obj = v.unwrap_or(serde_json::Value::Null);
        assert_eq!(obj["id"], "7700112233");
        assert_eq!(obj["author"], "ciin_rubi");
        assert_eq!(
            obj["url"],
            "https://www.tiktok.com/@ciin_rubi/video/7700112233"
        );
        assert_eq!(obj["cdn_url"], "https://cdn/v.mp4");
        assert_eq!(obj["likes"], 50);
    }

    #[test]
    fn cookie_header_supports_list_and_dict() {
        let list = serde_json::json!([
            {"name": "sessionid", "value": "s1"},
            {"name": "ttwid", "value": "t1"}
        ]);
        assert_eq!(
            cookie_header_from_value(&list).as_deref(),
            Some("sessionid=s1; ttwid=t1")
        );

        let dict = serde_json::json!({"sessionid": "abc"});
        assert_eq!(
            cookie_header_from_value(&dict).as_deref(),
            Some("sessionid=abc")
        );
    }
}
