# Port map: backend

4 of 9 units have a Rust port; no original changed since it was recorded.

## Ports

| Unit | Crate | In Rust | Kept in the original | Cases | Last diff | Last gate | Original | Last change |
| --- | --- | --- | --- | ---: | ---: | --- | --- | --- |
| `api/routes/config.py` | `rust/config-rs` | `load_config`, `save_config` | `get_config`, `update_config`, `ConfigUpdate` | 10 | 10/10 | passed (previous port) | unchanged | 2026-12-09: lifted to pure Rust (4 units), replay 26/26 |
| `api/routes/feed.py` | `rust/feed-rs` | `get_cache_key`, `get_cached_path`, `save_to_cache`, `enforce_cache_limits`, `get_cache_stats` | `init_cache`, `cleanup_old_cache`, `get_feed`, `get_feed_simple`, `cache_stats`, `clear_cache`, `proxy_video`, `download_cdn_video`, `thin_proxy_video`, `FeedRequest` | 705 | 705/705 | passed (previous port) | unchanged | 2026-12-09: lifted to pure Rust (4 units), replay 26/26 |
| `api/routes/following.py` | `rust/following-rs` | `load_following` | `save_following`, `get_following`, `add_following`, `remove_following`, `get_following_feed`, `FollowRequest` | 1 | 1/1 | passed (previous port) | unchanged | 2026-12-09: lifted to pure Rust (4 units), replay 26/26 |
| `api/routes/user.py` | `rust/user-rs` | `get_fallback_accounts` | `get_user_profile`, `get_multiple_profiles`, `get_user_videos`, `search_videos`, `get_suggested_accounts`, `fetch_profiles_with_avatars`, `UserProfile` | 1 | 1/1 | passed (previous port) | unchanged | 2026-12-09: lifted to pure Rust (4 units), replay 26/26 |

## Whole app

| Glue | Runs |
| --- | --- |
| `rust/app/src/units/auth_service.rs` | Rust only |
| `rust/app/src/units/config.rs` | Rust only |
| `rust/app/src/units/download_service.rs` | Rust only |
| `rust/app/src/units/feed.rs` | Rust only |
| `rust/app/src/units/following.rs` | Rust only |
| `rust/app/src/units/spa_service.rs` | Rust only |
| `rust/app/src/units/tiktok_client.rs` | Rust only |
| `rust/app/src/units/user.rs` | Rust only |

## Not ported yet

In the order `analyze` suggests.

| Unit | Status | Lines | Exports | Readiness |
| --- | --- | ---: | ---: | ---: |
| `api/` | ready | 0 | 0 | 100 |
| `run_windows.py` | blocked | 20 | 0 | 85 |
| `run_server.py` | blocked | 18 | 0 | 83 |
| `main.py` | blocked | 61 | 2 | 63 |
| `core/` | caution | 1353 | 5 | 0 |

3 of these units have no port on purpose (3 blocked, 0 kept in the original), so 2 units are left to port:

- `run_windows.py`: blocked, `uvicorn` has no Rust equivalent
- `run_server.py`: blocked, `uvicorn` has no Rust equivalent
- `main.py`: blocked, `fastapi` has no Rust equivalent; `uvicorn` has no Rust equivalent

Regenerate with `rust-anything map /workspace/scratch/forgejo/kv-tiktok/backend --write`. Commit this file: when the original changes upstream, the next map marks every port whose recording it outdated.
