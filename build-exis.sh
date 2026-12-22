#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")" && pwd)"
APP_DIR="$ROOT_DIR/app"
TAURI_DIR="$APP_DIR/src-tauri"
DIST_DIR="$ROOT_DIR/dist"
TAURI_VERSION="$(awk -F'"' '/"version"[[:space:]]*:/{print $4; exit}' app/src-tauri/tauri.conf.json)"
CARGO_VERSION="$(awk -F'"' '/^\[package\]/{p=1;next} /^\[/{p=0} p && /^version[[:space:]]*=/{print $2; exit}' app/src-tauri/Cargo.toml)"
if [ -z "$TAURI_VERSION" ] || [ "$TAURI_VERSION" != "$CARGO_VERSION" ]; then
  echo "ERROR: Version mismatch (tauri.conf.json=$TAURI_VERSION, Cargo.toml=$CARGO_VERSION)" >&2
  exit 1
fi
if [ -n "${GITHUB_REF_NAME:-}" ] && [[ "${GITHUB_REF_NAME}" == v* ]]; then
  TAG_VERSION="${GITHUB_REF_NAME#v}"
  if [ "$TAG_VERSION" != "$TAURI_VERSION" ]; then
    echo "ERROR: Release tag ($GITHUB_REF_NAME) does not match app version ($TAURI_VERSION)" >&2
    exit 1
  fi
fi
VERSION="$TAURI_VERSION"
APP_NAME="EXIS.app"
DMG_NAME="EXIS-v${VERSION}-AppleSilicon.dmg"

echo "==> [1/6] Running Rust unit tests & strict clippy audit..."
(cd "$TAURI_DIR" && cargo test --locked && cargo clippy --locked --all-targets -- -D warnings)

echo "==> [2/6] Building release fan helper (exis-fan-helper)..."
(cd "$TAURI_DIR" && cargo build --locked --release --bin exis-fan-helper)

echo "==> [3/6] Building EXIS.app release bundle..."
(cd "$APP_DIR" && cargo tauri build --bundles app)

BUNDLE_APP="$TAURI_DIR/target/release/bundle/macos/$APP_NAME"
HELPER_BIN="$TAURI_DIR/target/release/exis-fan-helper"

echo "==> [4/6] Embedding exis-fan-helper inside $APP_NAME & re-signing..."
cp "$HELPER_BIN" "$BUNDLE_APP/Contents/MacOS/exis-fan-helper"
chmod 755 "$BUNDLE_APP/Contents/MacOS/exis-fan-helper"
codesign --force --deep --sign - "$BUNDLE_APP"
codesign --verify --deep --strict "$BUNDLE_APP"

echo "==> [5/6] Packaging $DMG_NAME..."
rm -rf "$DIST_DIR" && mkdir -p "$DIST_DIR"
STAGE_DIR="$(mktemp -d)"
trap 'rm -rf "$STAGE_DIR"' EXIT
cp -R "$BUNDLE_APP" "$STAGE_DIR/$APP_NAME"
ln -s /Applications "$STAGE_DIR/Applications"
hdiutil create -volname "EXIS v${VERSION}" -srcfolder "$STAGE_DIR" -ov -format UDZO "$DIST_DIR/$DMG_NAME"

touch "$TAURI_DIR/target/.metadata_never_index"
rm -rf "$BUNDLE_APP"

echo "==> [6/6] Generating SHA-256 checksums..."
(cd "$DIST_DIR" && shasum -a 256 "$DMG_NAME" > SHA256SUMS.txt)
ls -lh "$DIST_DIR/$DMG_NAME"
cat "$DIST_DIR/SHA256SUMS.txt"
