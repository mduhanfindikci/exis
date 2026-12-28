#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
if [ -f "$ROOT_DIR/Cargo.toml" ]; then
  MANIFEST_ARGS=(--manifest-path "$ROOT_DIR/Cargo.toml")
else
  MANIFEST_ARGS=(--manifest-path "$ROOT_DIR/app/src-tauri/Cargo.toml")
fi

echo "==> [1/4] Verifying version consistency across workspace, Tauri & Homebrew Cask"
WS_V="$(awk -F'"' '/^\[workspace\.package\]/{p=1;next} /^\[/{p=0} p && /^version[[:space:]]*=/{print $2; exit}' "$ROOT_DIR/Cargo.toml")"
APP_V="$(awk -F'"' '/^\[package\]/{p=1;next} /^\[/{p=0} p && /^version[[:space:]]*=/{print $2; exit}' "$ROOT_DIR/app/src-tauri/Cargo.toml")"
TAURI_V="$(awk -F'"' '/"version"[[:space:]]*:/{print $4; exit}' "$ROOT_DIR/app/src-tauri/tauri.conf.json")"
CASK_V="$(awk -F'"' '/^[[:space:]]*version[[:space:]]+"/{print $2; exit}' "$ROOT_DIR/packaging/homebrew/exis.rb")"
if [ -z "$WS_V" ] || [ "$WS_V" != "$APP_V" ] || [ "$WS_V" != "$TAURI_V" ] || [ "$WS_V" != "$CASK_V" ]; then
  echo "ERROR: Version mismatch (Cargo.toml=$WS_V, app/src-tauri/Cargo.toml=$APP_V, tauri.conf.json=$TAURI_V, homebrew=$CASK_V)" >&2
  exit 1
fi
echo "OK: Version $WS_V consistent across all 4 manifests."

echo "==> [2/4] cargo fmt --all -- --check"
cargo fmt "${MANIFEST_ARGS[@]}" --all -- --check

echo "==> [3/4] cargo clippy --workspace --all-targets -- -D warnings"
cargo clippy "${MANIFEST_ARGS[@]}" --workspace --all-targets -- -D warnings

echo "==> [4/4] cargo test --workspace"
cargo test "${MANIFEST_ARGS[@]}" --workspace

echo "OK: All Rust quality gates passed."
