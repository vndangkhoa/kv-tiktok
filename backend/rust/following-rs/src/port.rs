//! The Rust port of `api/routes/following.py`.

#![forbid(unsafe_code)]

use std::path::Path;

/// Load list of followed creator usernames from `path`, returning empty on missing or corrupt JSON.
#[must_use]
pub fn load_following_at(path: &Path) -> Vec<String> {
    if !path.exists() {
        return Vec::new();
    }
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<String>>(&raw).unwrap_or_default()
}

/// Save list of followed creator usernames to `path` as pretty-printed JSON.
pub fn save_following_at(path: &Path, following: &[String]) -> Result<(), String> {
    let json = serde_json::to_string_pretty(following).map_err(|e| format!("ValueError: {e}"))?;
    std::fs::write(path, json).map_err(|e| format!("OSError: {e}"))
}

/// Add `raw_username` (stripping leading `@`) if not already present, persisting to `path`.
pub fn add_following_at(path: &Path, raw_username: &str) -> Result<Vec<String>, String> {
    let username = raw_username.trim_start_matches('@').to_owned();
    let mut following = load_following_at(path);
    if !following.iter().any(|u| u == &username) {
        following.push(username);
        save_following_at(path, &following)?;
    }
    Ok(following)
}

/// Remove `raw_username` (stripping leading `@`) if present, persisting to `path`.
pub fn remove_following_at(path: &Path, raw_username: &str) -> Result<Vec<String>, String> {
    let username = raw_username.trim_start_matches('@');
    let mut following = load_following_at(path);
    let before = following.len();
    following.retain(|u| u != username);
    if following.len() != before {
        save_following_at(path, &following)?;
    }
    Ok(following)
}

/// Port of `load_following` (`api/routes/following.py:15`).
pub fn load_following() -> Result<Vec<serde_json::Value>, String> {
    let items = load_following_at(Path::new("following.json"));
    Ok(items.into_iter().map(serde_json::Value::String).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn following_add_dedup_and_remove() {
        let dir = std::env::temp_dir().join(format!("kv_tiktok_fol_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("following.json");
        let _ = std::fs::remove_file(&path);

        assert!(load_following_at(&path).is_empty());

        let list = add_following_at(&path, "@ciin_rubi");
        assert_eq!(list.as_deref(), Ok(&["ciin_rubi".to_owned()][..]));

        let dup = add_following_at(&path, "ciin_rubi");
        assert_eq!(dup.as_deref(), Ok(&["ciin_rubi".to_owned()][..]));

        let removed = remove_following_at(&path, "@ciin_rubi");
        assert!(removed.is_ok_and(|v| v.is_empty()));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
