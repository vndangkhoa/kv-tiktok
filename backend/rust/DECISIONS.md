# Architecture Decision Records — `kv-tiktok` Pure Rust Rewrite

## ADR-001: Whole-App Port of `kv-tiktok/backend` to Standalone Rust Binary
Status: accepted (2026-12-09)
Context: `kv-tiktok/backend` is a Python 3 / FastAPI / Uvicorn HTTP server (16 files, 2,392 lines) powering the self-hosted `kv-tiktok` web application. The user requested rewriting `kv-tiktok` using `rust-anything`.
Decision: Port the entire `kv-tiktok/backend` server to a standalone pure Rust `axum` binary (`rust/app`) via `end-state: scaffold` unit crates wired into `rust/app` and lifted with `rust-anything app lift`, keeping the original Python code as reference until cutover.
Consequences: Eliminates Python runtime overhead on NAS/Docker deployments while keeping every API route and JSON contract intact.

## ADR-002: Keep React/Vite Frontend Outside Rust
Status: accepted (2026-12-09)
Context: `kv-tiktok/frontend` is a 1,625-line React + TypeScript + Vite + Tailwind SPA (`keep` units in `rust-anything analyze`).
Decision: Keep `frontend/` in React/TypeScript and have the Rust `axum` server serve compiled static assets (`frontend/dist/assets`) and SPA fallback (`index.html`), matching `backend/main.py:67-80`.
Consequences: Zero UI regressions; frontend builds remain standard `npm run build`.

## ADR-003: Replace Playwright / Crawl4AI / yt-dlp with Pure Rust `reqwest` (+ Optional `yt-dlp` Fallback)
Status: accepted (2026-12-09)
Context: `playwright`, `playwright-stealth`, `crawl4ai`, and `yt-dlp` have no 1:1 Rust crate equivalents and require heavy Chromium + Python runtimes.
Decision: Implement TikTok web/API/feed/user/video resolution and CDN/stream proxying using pure Rust `reqwest` (`rustls-tls`) + TikTok web/explore/TikWM HTTP endpoints (with optional `yt-dlp` subprocess fallback only if needed), while keeping browser/VNC routes (`/api/auth/login`, `/browser-login`, `/start-vnc`, `/check-vnc`, `/stop-vnc`) returning structured JSON responses matching the existing API contract.
Consequences: Tiny binary and Docker image (`linux/amd64` NAS compatible) with zero Chromium/Python runtime dependency in production.

## ADR-004: Preserve HTTP Routes, Port, Config Schemas & Filesystem Layout
Status: accepted (2026-12-09)
Context: The React frontend and NAS Docker volumes depend on existing endpoints and files (`config.json`, `following.json`, `cookies.json`, `user_agent.json`, `downloads/`, temp LRU cache).
Decision: Keep default port `8002` (overridable via `PORT`), all route prefixes (`/health`, `/api/auth/*`, `/api/feed/*`, `/api/download/*`, `/api/following/*`, `/api/config`, `/api/user/*`, SPA fallback), `ADMIN_PASSWORD` (`admin123` default), and identical JSON schemas and status codes.
Consequences: Existing Docker volumes, `cookies.json`, `following.json`, and frontend builds work unmodified.

## ADR-005: Rust Crate Stack
Status: accepted (2026-12-09)
Context: FastAPI/Uvicorn/httpx/pydantic/hashlib need idiomatic, well-supported Rust equivalents.
Decision: Use `tokio`, `axum`, `tower-http` (`cors`, `fs`), `reqwest` (`rustls-tls`, `stream`, `json`), `serde`/`serde_json`, `md-5`/`hex`, `rand`, and `regex`, targeting `linux/amd64`.
Consequences: Fast compile times, async concurrency, and native HTTP `Range` streaming.

## ADR-006: Contract-Level HTTP Equivalence Bar
Status: accepted (2026-12-09)
Context: Responses include generated tokens (e.g. `admin-login` session token) and live upstream TikTok data.
Decision: Enforce contract-level HTTP equivalence: exact HTTP status codes, `Content-Type` / `Accept-Ranges` / `Content-Range` headers, and exact JSON structure, normalizing dynamic fields (`timestamps`, `uuids`, generated tokens) via `app record` normalizers/bindings.
Consequences: Deterministic CI replay via `rust-anything app replay`.

## ADR-007: Wave Checkpoints
Status: accepted (2026-12-09)
Context: Whole-app ports require clear synchronization points with the user.
Decision: Stop and report at Checkpoint 1 (Recording + Front Door), after Wave 0 (`config`, `following`, `auth`), after Wave 1 (`user`, `feed`), after Wave 2 (`download`, `spa_health`), and before `app lift` / cutover.
Consequences: Each wave is verified independently against `app replay` before proceeding.

## ADR-008: Attest 5 families: command, flag, route, env, error-path
Status: accepted (2026-12-09)
Context: the ledger cannot prove these families complete (`command`: unknown, 0 listed, 4 not listed; `flag`: unknown, 0 listed, 4 not listed; `route`: partial, 33 listed, 17 not listed; `env`: partial, 6 listed, 4 not listed; `error-path`: partial, 31 listed, 0 not listed)
Decision: attested by a person, because User-approved attestation: FastAPI APIRouter routes and Python runtime deps (uvicorn, playwright, crawl4ai, yt-dlp) are replaced by pure Rust axum handlers (ADR-001, ADR-003) and verified by 26 HTTP cases
Consequences: `app lift` accepts the families as they are listed today; the attestation stops holding as soon as the ledger of any of them changes, and a new one is then needed

## ADR-009: Waive 185 obligations
Status: accepted (2026-12-09)
Context: no recorded case exercises 185 obligations: `env:HOME`, `env:OPENAI_API_KEY`, `env:TEMP`, `env:TMP`, `env:TMPDIR`, `env:USERPROFILE`, `error:api/routes/auth.py#admin_get_cookies:raise HTTPException(status_code=401, detail="Unauthorized")`, `error:api/routes/auth.py#admin_login:raise HTTPException(status_code=401, detail="Invalid passwor`, `error:api/routes/auth.py#admin_update_cookies:raise`, `error:api/routes/auth.py#admin_update_cookies:raise HTTPException(status_code=400, detail="Invalid cookies` and 175 more, listed in rust/obligations-decisions.toml
Decision: waived, because User-approved waiver: unbridged FastAPI/Pydantic/Playwright/Crawl4AI Python exports, relative router paths, HTTPException raises, and temp/unused env vars are replaced by rust/app handlers verified by 26/26 app-cases/http replay (ADR-001, ADR-003)
Consequences: `app lift` no longer stops on them, and nothing proves the lifted program reproduces them; delete the entry from the decisions file to make them block again
