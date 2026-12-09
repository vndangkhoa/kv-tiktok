//! The Rust port of `api/routes/config.py`.

#![forbid(unsafe_code)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// Returns the default `kv-tiktok` configuration matching `DEFAULT_CONFIG` (`api/routes/config.py:17`).
#[must_use]
pub fn default_config() -> serde_json::Value {
    serde_json::json!({
        "proxy_mode": "auto",
        "cache_enabled": true,
        "cache_max_mb": 500,
        "suggested_accounts": [
            {"username": "@ciin_rubi", "label": "👑 CiiN - Lisa of Vietnam"},
            {"username": "@hoaa.hanassii", "label": "💃 Đào Lê Phương Hoa - Queen of Wiggle"},
            {"username": "@hoa_2309", "label": "🔥 Ngô Ngọc Hòa - Hot Trend"},
            {"username": "@minah.ne", "label": "🎵 Minah - K-pop Dancer"},
            {"username": "@lebong95", "label": "💪 Lê Bống - Fitness Dance"},
            {"username": "@po.trann77", "label": "✨ Trần Thanh Tâm"},
            {"username": "@gamkami", "label": "🎱 Gấm Kami - Cute Style"},
            {"username": "@quynhalee", "label": "🎮 Quỳnh Alee - Gaming Dance"},
            {"username": "@tieu_hy26", "label": "👰 Tiểu Hý - National Wife"},
            {"username": "@changmie", "label": "🎤 Changmie - Singer/Mashups"},
            {"username": "@vuthuydien", "label": "😄 Vũ Thụy Điển - Humor"},
        ],
        "app_name": "kv-tiktok",
        "version": "1.0.0"
    })
}

fn default_config_path() -> PathBuf {
    if Path::new("api/routes/config.py").exists() {
        PathBuf::from("config.json")
    } else if Path::new("../../api/routes/config.py").exists() {
        PathBuf::from("../../config.json")
    } else {
        PathBuf::from("config.json")
    }
}

/// Load configuration from a given path, falling back to [`default_config`] on missing or invalid JSON.
pub fn load_config_at(path: &Path, stdout: &mut String) -> serde_json::Value {
    if path.exists() {
        match std::fs::read_to_string(path) {
            Ok(raw) => match serde_json::from_str::<serde_json::Value>(&raw) {
                Ok(val) => return val,
                Err(e) => {
                    let _ = writeln!(stdout, "Config load error: {e}");
                }
            },
            Err(e) => {
                let _ = writeln!(stdout, "Config load error: {e}");
            }
        }
    }
    default_config()
}

/// Save configuration to a given path as formatted UTF-8 JSON.
pub fn save_config_at(path: &Path, config: &serde_json::Value, stdout: &mut String) {
    match serde_json::to_string_pretty(config) {
        Ok(serialized) => {
            if let Err(e) = std::fs::write(path, serialized) {
                let _ = writeln!(stdout, "Config save error: {e}");
            }
        }
        Err(e) => {
            let _ = writeln!(stdout, "Config save error: {e}");
        }
    }
}

/// Apply partial updates (`proxy_mode`, `cache_enabled`, `cache_max_mb`, `suggested_accounts`) to config at `path`.
pub fn patch_config_at(
    path: &Path,
    updates: &serde_json::Value,
    stdout: &mut String,
) -> serde_json::Value {
    let mut cfg = load_config_at(path, stdout);
    if let (Some(obj), Some(upd)) = (cfg.as_object_mut(), updates.as_object()) {
        for key in [
            "proxy_mode",
            "cache_enabled",
            "cache_max_mb",
            "suggested_accounts",
        ] {
            if let Some(val) = upd.get(key)
                && !val.is_null()
            {
                obj.insert(key.to_owned(), val.clone());
            }
        }
    }
    save_config_at(path, &cfg, stdout);
    cfg
}

/// Port of `load_config` (`api/routes/config.py:39`).
pub fn load_config(stdout: &mut String) -> Result<serde_json::Value, String> {
    Ok(load_config_at(&default_config_path(), stdout))
}

/// Port of `save_config` (`api/routes/config.py:51`).
pub fn save_config(config: serde_json::Value, stdout: &mut String) -> Result<(), String> {
    save_config_at(&default_config_path(), &config, stdout);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_has_expected_fields() {
        let cfg = default_config();
        assert_eq!(cfg["proxy_mode"], "auto");
        assert_eq!(cfg["cache_enabled"], true);
        assert_eq!(cfg["cache_max_mb"], 500);
        assert_eq!(cfg["app_name"], "kv-tiktok");
        assert_eq!(cfg["version"], "1.0.0");
        let accounts = cfg["suggested_accounts"].as_array();
        assert!(accounts.is_some_and(|a| a.len() == 11));
    }

    #[test]
    fn load_save_and_patch_roundtrip() {
        let dir = std::env::temp_dir().join(format!("kv_tiktok_cfg_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let cfg_path = dir.join("config.json");
        let _ = std::fs::remove_file(&cfg_path);

        let mut out = String::new();
        let initial = load_config_at(&cfg_path, &mut out);
        assert_eq!(initial["proxy_mode"], "auto");

        let updated = patch_config_at(
            &cfg_path,
            &serde_json::json!({"proxy_mode": "thin", "cache_max_mb": 256}),
            &mut out,
        );
        assert_eq!(updated["proxy_mode"], "thin");
        assert_eq!(updated["cache_max_mb"], 256);
        assert_eq!(updated["cache_enabled"], true);

        let reloaded = load_config_at(&cfg_path, &mut out);
        assert_eq!(reloaded["proxy_mode"], "thin");
        assert_eq!(reloaded["cache_max_mb"], 256);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
