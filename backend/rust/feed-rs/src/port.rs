//! The Rust port of `api/routes/feed.py`.

#![forbid(unsafe_code)]

use std::fmt::Write as _;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use md5::{Digest as _, Md5};

const MAX_CACHE_SIZE_MB: u64 = 500;
const MAX_CACHE_FILES: usize = 30;
const CACHE_TTL_SECS: u64 = 2 * 3600;

/// Directory for the LRU MP4 cache (`<temp_dir>/kv_tiktok_cache`).
#[must_use]
pub fn cache_dir() -> PathBuf {
    std::env::temp_dir().join("kv_tiktok_cache")
}

/// Clear all cached videos and recreate the cache directory.
pub fn clear_cache() -> Result<(), String> {
    let dir = cache_dir();
    if dir.exists() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("OSError: {e}"))
}

/// Save raw MP4 bytes directly to the LRU cache for `url`, returning the cached file path.
pub fn save_bytes_to_cache(url: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let dir = cache_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("OSError: {e}"))?;
    let key = get_cache_key(url.to_owned())?;
    let cached_file = dir.join(format!("{key}.mp4"));
    std::fs::write(&cached_file, bytes).map_err(|e| format!("OSError: {e}"))?;
    let mut out = String::new();
    let _ = enforce_cache_limits(&mut out);
    Ok(cached_file)
}

/// Extract numeric TikTok video ID from a TikTok video URL, falling back to `"tiktok_video"`.
#[must_use]
pub fn extract_video_id(url: &str) -> String {
    if let Some(pos) = url.find("/video/") {
        let rest = &url[pos + 7..];
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if !digits.is_empty() {
            return digits;
        }
    }
    "tiktok_video".to_owned()
}

/// Port of `get_cache_key` (`api/routes/feed.py:33`).
pub fn get_cache_key(url: String) -> Result<String, String> {
    let digest = Md5::digest(url.as_bytes());
    let mut out = String::with_capacity(32);
    for b in digest {
        let _ = write!(out, "{b:02x}");
    }
    Ok(out)
}

/// Port of `get_cached_path` (`api/routes/feed.py:37`).
pub fn get_cached_path(url: String) -> Result<Option<String>, String> {
    let cache_key = get_cache_key(url)?;
    let cached_file = cache_dir().join(format!("{cache_key}.mp4"));
    if !cached_file.exists() {
        return Ok(None);
    }
    let Ok(meta) = std::fs::metadata(&cached_file) else {
        return Ok(None);
    };
    let age = meta
        .modified()
        .ok()
        .and_then(|m| SystemTime::now().duration_since(m).ok())
        .unwrap_or(Duration::ZERO);
    if age < Duration::from_secs(CACHE_TTL_SECS) {
        if let Ok(f) = std::fs::OpenOptions::new().write(true).open(&cached_file) {
            let _ = f.set_modified(SystemTime::now());
        }
        return Ok(Some(cached_file.to_string_lossy().into_owned()));
    }
    let _ = std::fs::remove_file(&cached_file);
    Ok(None)
}

/// Port of `save_to_cache` (`api/routes/feed.py:55`).
pub fn save_to_cache(url: String, source_path: String) -> Result<String, String> {
    if source_path.contains('\0') {
        return Err("ValueError: embedded null byte".to_owned());
    }
    let src = Path::new(&source_path);
    match std::fs::metadata(src) {
        Ok(meta) => {
            if meta.is_dir() {
                return Err(format!(
                    "IsADirectoryError: [Errno 21] Is a directory: '{source_path}'"
                ));
            }
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Err(format!(
                "FileNotFoundError: [Errno 2] No such file or directory: '{source_path}'"
            ));
        }
        Err(e) => return Err(format!("OSError: {e}")),
    }

    let dir = cache_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("OSError: {e}"))?;
    let cache_key = get_cache_key(url)?;
    let cached_file = dir.join(format!("{cache_key}.mp4"));

    std::fs::copy(src, &cached_file).map_err(|e| match e.kind() {
        ErrorKind::NotFound => format!("FileNotFoundError: {e}"),
        _ => format!("OSError: {e}"),
    })?;

    let mut out = String::new();
    enforce_cache_limits(&mut out)?;
    Ok(cached_file.to_string_lossy().into_owned())
}

/// Port of `enforce_cache_limits` (`api/routes/feed.py:68`).
pub fn enforce_cache_limits(stdout: &mut String) -> Result<(), String> {
    let dir = cache_dir();
    if !dir.exists() {
        return Ok(());
    }
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(());
    };
    let mut files: Vec<(PathBuf, SystemTime, u64)> = Vec::new();
    let mut total_size: u64 = 0;

    for entry in entries.flatten() {
        let fpath = entry.path();
        if let Ok(meta) = std::fs::metadata(&fpath)
            && meta.is_file()
        {
            let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            let len = meta.len();
            total_size = total_size.saturating_add(len);
            files.push((fpath, mtime, len));
        }
    }

    files.sort_by_key(|x| x.1);
    let max_bytes = MAX_CACHE_SIZE_MB * 1024 * 1024;
    let mut idx = 0;
    while (files.len().saturating_sub(idx) > MAX_CACHE_FILES || total_size > max_bytes)
        && idx < files.len()
    {
        let (ref fpath, _, sz) = files[idx];
        if std::fs::remove_file(fpath).is_ok() {
            total_size = total_size.saturating_sub(sz);
            let _ = writeln!(stdout, "CACHE: Removed {} (LRU)", fpath.display());
        }
        idx += 1;
    }
    Ok(())
}

/// Port of `get_cache_stats` (`api/routes/feed.py:115`).
pub fn get_cache_stats() -> Result<serde_json::Value, String> {
    let dir = cache_dir();
    if !dir.exists() {
        return Ok(serde_json::json!({ "files": 0, "size_mb": 0.0 }));
    }
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(serde_json::json!({ "files": 0, "size_mb": 0.0 }));
    };
    let mut total: u64 = 0;
    let mut count: usize = 0;
    for entry in entries.flatten() {
        if let Ok(meta) = entry.metadata()
            && meta.is_file()
        {
            total = total.saturating_add(meta.len());
            count += 1;
        }
    }
    let size_mb = ((total as f64 / 1024.0 / 1024.0) * 100.0).round() / 100.0;
    Ok(serde_json::json!({ "files": count, "size_mb": size_mb }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_cache_key_matches_python_hashlib() {
        let key = get_cache_key("https://www.tiktok.com/@a/video/123".to_owned());
        assert_eq!(key.as_deref(), Ok("85c51d84607f97f4b5df6399b9654ee3"));
    }

    #[test]
    fn extract_video_id_parses_digits_or_fallback() {
        assert_eq!(
            extract_video_id("https://www.tiktok.com/@user/video/7400123456789?is_copy=1"),
            "7400123456789"
        );
        assert_eq!(
            extract_video_id("https://example.com/other"),
            "tiktok_video"
        );
    }

    #[test]
    fn save_to_cache_errors_on_missing_and_dir() {
        let missing = save_to_cache("https://a.example".to_owned(), "/no/such/file".to_owned());
        assert!(missing.is_err_and(|e| e.starts_with("FileNotFoundError:")));

        let is_dir = save_to_cache("https://a.example".to_owned(), ".".to_owned());
        assert!(is_dir.is_err_and(|e| e.starts_with("IsADirectoryError:")));
    }

    #[test]
    fn save_bytes_hit_and_clear_roundtrip() {
        let _ = clear_cache();
        let url = "https://www.tiktok.com/@kv/video/987654321";
        let saved = save_bytes_to_cache(url, b"0000ftypmp42testpayload");
        assert!(saved.is_ok());

        let hit = get_cached_path(url.to_owned());
        assert!(hit.is_ok_and(|p| p.is_some()));

        let stats = get_cache_stats();
        assert!(stats.is_ok_and(|s| s["files"] == 1));

        let _ = clear_cache();
        let empty = get_cache_stats();
        assert!(empty.is_ok_and(|s| s["files"] == 0 && s["size_mb"] == 0.0));
    }
}
