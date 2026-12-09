# Research: `axum`, `tower-http`, and `reqwest` Compatibility Notes

## Sources Inspected
- `backend/main.py:45-85`
- `backend/api/routes/config.py:13-89`
- `backend/api/routes/following.py:12-98`
- `backend/api/routes/auth.py:72-260`
- `backend/api/routes/feed.py:22-463`
- `backend/api/routes/download.py:1-30`

## Traps & Parity Details
1. **CORS (`main.py:46-52`):** FastAPI configures `allow_origins=["http://localhost:5173", "http://127.0.0.1:5173", "*"]`, `allow_credentials=True`, `allow_methods=["*"]`, `allow_headers=["*"]`. `tower_http::cors::CorsLayer::permissive()` or explicit origin/method/header configuration must allow preflight and `Access-Control-Allow-Origin`.
2. **Router Prefix & Empty Sub-routes (`main.py:55-60`, `config.py:60`, `following.py:36`, `feed.py:142`, `download.py:14`):** FastAPI mounts `router` at `/api/config` with `@router.get("")`, so the live URL is `/api/config` (without trailing slash) AND FastAPI redirects or matches `/api/config/`. In `axum`, register `/api/config` directly on the router (and `/api/following`, `/api/feed`, `/api/download`) without expecting `nest` to match an empty path identically unless explicitly routed.
3. **Config File Path (`config.py:14`):** `CONFIG_FILE = os.path.join(os.path.dirname(__file__), "../../config.json")`, which resolves relative to the backend root (`config.json` in `backend/`), whereas `following.py:12`, `playwright_manager.py:30`, and `download_service.py:11` resolve `following.json`, `cookies.json`, and `downloads/` relative to CWD.
4. **Admin Session & Password (`auth.py:161-190`):** `ADMIN_PASSWORD = "admin123"` (note `auth.py:161` hardcodes `"admin123"`). `_admin_sessions` is an in-memory `set` of `secrets.token_urlsafe(32)` tokens; `admin-login` returns `{"status": "success", "token": ...}` on match or `401 {"detail": "Invalid password"}`.
5. **Cookie Format Dual Support (`auth.py:100-119, 200-237`):** `cookies.json` may be stored as either a JSON `dict` (`{"sessionid": "..."}`) OR a JSON `list` of Cookie-Editor objects (`[{"name": "sessionid", "value": "..."}]`). Note trap in `auth.py:251`: `admin-get-cookies` calls `cookies.items()`, which assumes `dict` (and returns `{}` on exception if `list`).
6. **FileResponse & Range Streaming (`feed.py:227-263`, `download.py:23-29`):** `feed.py` sets `Accept-Ranges: bytes`, `Cache-Control: public, max-age=3600`, `media_type="video/mp4"`, and optional `Content-Disposition: attachment; filename="<video_id>.mp4"`. `download.py` lists `downloads/` and matches `filename.startswith(video_id)`, returning `404 {"detail": "File not found"}` if missing (ensure `downloads/` exists and guard against `..` traversal).
