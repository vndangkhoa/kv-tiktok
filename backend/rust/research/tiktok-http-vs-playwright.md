# Research: Replacing Playwright / Crawl4AI / yt-dlp with Pure Rust HTTP

## Sources Inspected
- `backend/core/tiktok_api_service.py:16-356`
- `backend/core/playwright_manager.py:30-350`
- `backend/core/download_service.py:15-122`
- `backend/api/routes/user.py:30-309`
- `backend/api/routes/feed.py:198-463`

## Findings & Parity Strategy
1. **Unauthenticated Guards (`user.py:40-41, 124-125, 165-166`, `following.py:83-84`):**
   - `GET /api/user/profile`, `GET /api/user/videos`, `GET /api/user/search`, and `GET /api/following/feed` (when `following` is non-empty) check `cookies, _ = load_stored_credentials()` and return HTTP `401 {"detail": "Not authenticated"}` when no cookies are stored.
   - `GET /api/user/suggested` works without cookies, returning `{"accounts": get_fallback_accounts()[:limit], "cached": False, "fallback": True}` (`user.py:218-220, 285-309`).
2. **Direct TikTok HTTP Endpoints (`tiktok_api_service.py:140, 198, 258, 322`):**
   - User detail: `GET https://www.tiktok.com/api/user/detail/?uniqueId={username}`
   - User videos: `GET https://www.tiktok.com/api/post/item_list/?secUid={secUid}&count={count}&cursor={cursor}`
   - Search: `GET https://www.tiktok.com/api/search/general/full/?keyword={query}&offset={cursor}&...` and fallback `/api/search/item/full/`
   - Can be supplemented with TikTok `/api/explore/item_list/` and `tikwm.com/api/` for cookie-free / resilient MP4 & feed resolution in `reqwest`.
3. **CDN Video Proxy (`feed.py:241-265, 357-463`):**
   - `proxy_video` caches by MD5 of `cdn_url or url` in `<tmpdir>/kv_tiktok_cache/<md5>.mp4` (max 30 files, 500 MB, 2h TTL).
   - `thin_proxy_video` streams directly from `cdn_url` with `User-Agent`, `Referer: https://www.tiktok.com/`, `Origin: https://www.tiktok.com`, `Cookie`, and `Range: bytes=0-`.
4. **Browser/VNC Auth Routes (`auth.py:32-70, 130-155`):**
   - Because production Rust binary drops Chromium (`ADR-003`), `/api/auth/login`, `/browser-login`, `/start-vnc`, `/check-vnc`, `/stop-vnc` return structured JSON payloads matching `BrowserLoginResponse` / VNC status schema explaining to use Cookie-Editor or `/admin` cookie import when headless browser automation is disabled.
