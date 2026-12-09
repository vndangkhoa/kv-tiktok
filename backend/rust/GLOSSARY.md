# Domain Glossary — `kv-tiktok`

| Original (Python / TS) | Meaning | Rust Name (`rust/*`) |
|---|---|---|
| `Video` (`frontend/src/types/index.ts`, `_extract_video_data`) | Normalized TikTok video metadata (`id`, `url`, `author`, `description`, `thumbnail`, `cdn_url`, `views`, `likes`, `has_product`) | `VideoItem` (`struct VideoItem`) |
| `UserProfile` (`api/routes/user.py:18`) | TikTok creator profile (`username`, `nickname`, `avatar`, `bio`, `followers`, `following`, `likes`, `verified`) | `UserProfile` (`struct UserProfile`) |
| `DEFAULT_CONFIG` / `ConfigUpdate` (`api/routes/config.py:17,66`) | App settings persisted in `config.json` (`proxy_mode`, `cache_enabled`, `cache_max_mb`, `suggested_accounts`, `app_name`, `version`) | `AppConfig` / `ConfigUpdate` |
| `FOLLOWING_FILE` (`api/routes/following.py:12`) | List of followed creator usernames (without `@`) stored in `following.json` | `FollowingStore` (`Vec<String>`) |
| `COOKIES_FILE` / `USER_AGENT_FILE` (`core/playwright_manager.py:30-31`) | Stored TikTok session cookies (`list` or `dict`) and UA persisted in `cookies.json` & `user_agent.json` | `CookieEntry` / `CookieJarFile` |
| `_admin_sessions` (`api/routes/auth.py:164`) | In-memory active admin session bearer tokens issued by `POST /api/auth/admin-login` | `AdminSessions` (`HashSet<String>`) |
| `CACHE_DIR` / `get_cache_stats` (`api/routes/feed.py:23,115`) | Temp-dir LRU MP4 cache (`kv_tiktok_cache`, max 30 files / 500 MB / 2h TTL) | `VideoCache` / `CacheStats` |
| `DownloadResult` (`core/download_service.py:70`) | Result JSON `{ status, filename, title, id }` for downloaded MP4 in `downloads/` | `DownloadResult` |
