# Final Handoff — `kv-tiktok/backend` Pure Rust Rewrite (Lifted)

- **Status:** Lifted pure Rust standalone binary (`rust/app`, zero Python/Playwright runtime dependency).
- **Binary:** `backend/rust/app/target/release/uvicorn` (`4.4M`, default port `8002`, `PORT` env override).
- **Replay Status:** `26/26 cases passed` ([replay-report.md](app-cases/replay-report.md)), `0` fallbacks.
- **Obligations Status:** `0` blockers (`185` waived under `ADR-009`, `5` incomplete families attested under `ADR-008`: `command`, `flag`, `route`, `env`, `error-path`).

## Key Files
- Plan & Claims: [MAP.md](MAP.md)
- Generated Port Status: [PORT_MAP.md](PORT_MAP.md)
- Decisions: [DECISIONS.md](DECISIONS.md) (`ADR-001`..`ADR-009`)
- Obligations Decisions: [obligations-decisions.toml](obligations-decisions.toml)
- Unit Crates: `rust/config-rs`, `rust/following-rs`, `rust/user-rs`, `rust/feed-rs`, `rust/kv-http`
- Binary Modules: `rust/app/src/main.rs`, `rust/app/src/units/` (`config.rs`, `following.rs`, `user.rs`, `feed.rs`, `auth_service.rs`, `tiktok_client.rs`, `download_service.rs`, `spa_service.rs`)
- Cutover & Container: [cutover.sh](cutover.sh), [../../Dockerfile.rust](../../Dockerfile.rust)
