# Migration Map — `kv-tiktok/backend`

- **Goal:** Pure Rust standalone `axum` binary (`rust/app`, status: `lifted`) replacing Python FastAPI (`kv-tiktok/backend`), keeping React `frontend/` external and served via `frontend/dist`.
- **ADRs:** [DECISIONS.md](DECISIONS.md) (`ADR-001` through `ADR-009`)
- **Glossary:** [GLOSSARY.md](GLOSSARY.md)
- **Research:** [axum-reqwest.md](research/axum-reqwest.md), [tiktok-http-vs-playwright.md](research/tiktok-http-vs-playwright.md)
- **Cutover & Docker:** [cutover.sh](cutover.sh), [../../Dockerfile.rust](../../Dockerfile.rust)

## Wave Plan

| Wave | Unit | Original Source | State | Notes |
|---|---|---|---|---|
| 0 | `config` | `api/routes/config.py` | `done` | `config-rs` gate passed (10/10); wired `GET/PATCH /api/config`; 26/26 replay |
| 0 | `following` | `api/routes/following.py` | `done` | `following-rs` gate passed (1/1); wired `/api/following*`; 26/26 replay |
| 0 | `auth` | `api/routes/auth.py` + `cookies.json` | `done` | `auth_service.rs` (3 tests pass); wired `/api/auth/*`; 26/26 replay (30.8% fallback) |
| 1 | `user` | `api/routes/user.py` + `core/tiktok_api_service.py` | `done` | `user-rs` gate passed (1/1); wired `/api/user/*` + `tiktok_client.rs`; 26/26 replay |
| 1 | `feed` | `api/routes/feed.py` | `done` | `feed-rs` gate passed (705/705); wired `/api/feed*`; 26/26 replay (7.7% fallback) |
| 2 | `download` | `api/routes/download.py` + `core/download_service.py` | `done` | `download_service.rs` (1 test pass); wired `/api/download*`; 26/26 replay |
| 2 | `spa_health` | `main.py` | `done` | `spa_service.rs` (2 tests pass); wired `/health` & `*` SPA; 26/26 replay (`0.0%` fallback) |

## Out of Scope
- `frontend/` React + Vite TypeScript UI (kept in TypeScript per `ADR-002`).
- Headless Chromium runtime (`playwright`, `crawl4ai`) in production binary (`ADR-003`).
