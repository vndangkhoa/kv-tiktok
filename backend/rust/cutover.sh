#!/usr/bin/env bash
set -euo pipefail

# Cutover script for kv-tiktok backend: pure Rust standalone binary (replaces Python/Uvicorn/Playwright).
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BACKEND_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
REPO_ROOT="$(cd "$BACKEND_DIR/.." && pwd)"
APP_DIR="$SCRIPT_DIR/app"
RELEASE_BIN="$APP_DIR/target/release/uvicorn"

echo "==> Building pure Rust release binary in $APP_DIR"
cargo build --release --manifest-path "$APP_DIR/Cargo.toml"

if command -v rust-anything >/dev/null 2>&1; then
  echo "==> Verifying 26 HTTP replay cases against release binary"
  rust-anything app replay "$BACKEND_DIR" --build "$RELEASE_BIN"
fi

echo ""
echo "Cutover ready:"
echo "  Binary:     $RELEASE_BIN"
echo "  Run server: (cd \"$BACKEND_DIR\" && PORT=\${PORT:-8002} \"$RELEASE_BIN\")"
echo "  Docker:     docker build -f \"$REPO_ROOT/Dockerfile.rust\" -t kv-tiktok-rust \"$REPO_ROOT\""
