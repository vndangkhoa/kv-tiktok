#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}"

BLA_BIN="${BLA_BIN:-}"
if [ -z "${BLA_BIN}" ]; then
  if command -v bla >/dev/null 2>&1; then
    BLA_BIN="bla"
  else
    BLA_BIN="npx -y bla-agents@3.8.3"
  fi
fi

SEED="$(node -e "console.log(JSON.parse(require('fs').readFileSync('bla.config.json','utf8')).seed)")"

echo "[1/3] BLA packaging gate lint..."
${BLA_BIN} lint . --json | node -e '
  const d = JSON.parse(require("fs").readFileSync(0, "utf8"));
  console.log("  shouldRefuseBankrupt:", d.shouldRefuseBankrupt, "blocking:", (d.blocking || []).length);
  if (d.shouldRefuseBankrupt) process.exit(2);
'

BIN_PATH="${ROOT}/backend/rust/app/target/release/uvicorn"
if [ ! -x "${BIN_PATH}" ]; then
  echo "[2/3] Building release binary for staging BLA check..."
  cargo build --release --manifest-path "${ROOT}/backend/rust/app/Cargo.toml"
else
  echo "[2/3] Using existing release binary: ${BIN_PATH}"
fi

echo "[3/3] Staging BLA ELF protect verification (temporary copy)..."
STAGE_DIR="$(mktemp -d)"
trap 'rm -rf "${STAGE_DIR}"' EXIT
cp "${BIN_PATH}" "${STAGE_DIR}/kv-tiktok"

${BLA_BIN} protect "${STAGE_DIR}/kv-tiktok" -o "${STAGE_DIR}/kv-tiktok.bla" --intensity bankrupt --seed "${SEED}" --json > "${STAGE_DIR}/bin-report.json"
test -s "${STAGE_DIR}/kv-tiktok.bla"
chmod +x "${STAGE_DIR}/kv-tiktok.bla"
node -e '
  const r = JSON.parse(require("fs").readFileSync("'"${STAGE_DIR}"'/bin-report.json", "utf8"));
  const a = r.afterAudit || r.verification || {};
  const est = a.agentEstimates?.[0] || {};
  console.log("  verdict:", est.outcomeVerdict || "protected", "tokens:", est.estimatedInputTokens || 0, "headline:", a.headlineWarning || "ok");
'
echo "BLA verification complete (git source untouched)."
