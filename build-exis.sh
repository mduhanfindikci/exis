#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")" && pwd)"
APP_DIR="$ROOT_DIR/app"
TAURI_DIR="$APP_DIR/src-tauri"
DIST_DIR="$ROOT_DIR/dist"
ENTITLEMENTS="$TAURI_DIR/Entitlements.plist"

WS_VERSION="$(awk -F'"' '/^\[workspace\.package\]/{p=1;next} /^\[/{p=0} p && /^version[[:space:]]*=/{print $2; exit}' "$ROOT_DIR/Cargo.toml")"
CARGO_VERSION="$(awk -F'"' '/^\[package\]/{p=1;next} /^\[/{p=0} p && /^version[[:space:]]*=/{print $2; exit}' "$TAURI_DIR/Cargo.toml")"
TAURI_VERSION="$(awk -F'"' '/"version"[[:space:]]*:/{print $4; exit}' "$TAURI_DIR/tauri.conf.json")"
CASK_VERSION="$(awk -F'"' '/^[[:space:]]*version[[:space:]]+"/{print $2; exit}' "$ROOT_DIR/packaging/homebrew/exis.rb")"
if [ -z "$WS_VERSION" ] || [ "$WS_VERSION" != "$CARGO_VERSION" ] || [ "$WS_VERSION" != "$TAURI_VERSION" ] || [ "$WS_VERSION" != "$CASK_VERSION" ]; then
  echo "ERROR: Version mismatch (Cargo.toml=$WS_VERSION, app/src-tauri/Cargo.toml=$CARGO_VERSION, tauri.conf.json=$TAURI_VERSION, homebrew=$CASK_VERSION)" >&2
  exit 1
fi
if [ -n "${EXIS_RELEASE_TAG:-}" ]; then
  if [ "${EXIS_RELEASE_TAG}" != "v${TAURI_VERSION}" ]; then
    echo "ERROR: Release tag ($EXIS_RELEASE_TAG) does not match app version (v$TAURI_VERSION)" >&2
    exit 1
  fi
elif [ -n "${GITHUB_REF_NAME:-}" ] && [[ "${GITHUB_REF_NAME}" == v* ]]; then
  TAG_VERSION="${GITHUB_REF_NAME#v}"
  if [ "$TAG_VERSION" != "$TAURI_VERSION" ]; then
    echo "ERROR: Release tag ($GITHUB_REF_NAME) does not match app version ($TAURI_VERSION)" >&2
    exit 1
  fi
fi
if [ ! -f "$ENTITLEMENTS" ]; then
  echo "ERROR: Missing entitlements file at $ENTITLEMENTS" >&2
  exit 1
fi

VERSION="$TAURI_VERSION"
APP_NAME="EXIS.app"
DMG_NAME="EXIS-v${VERSION}-AppleSilicon.dmg"
SIGN_ID="${APPLE_SIGNING_IDENTITY:-}"
REQUIRE_NOTARY="${EXIS_REQUIRE_NOTARIZATION:-0}"

notary_configured() {
  if [ -n "${APPLE_NOTARY_PROFILE:-}" ]; then
    return 0
  fi
  if [ -n "${APPLE_ID:-}" ] && [ -n "${APPLE_TEAM_ID:-}" ] && [ -n "${APPLE_APP_SPECIFIC_PASSWORD:-}" ]; then
    return 0
  fi
  if [ -n "${APPLE_API_KEY_PATH:-}" ] && [ -n "${APPLE_API_KEY_ID:-}" ] && [ -n "${APPLE_API_ISSUER_ID:-}" ]; then
    return 0
  fi
  return 1
}

submit_notary() {
  local artifact="$1"
  if [ -n "${APPLE_NOTARY_PROFILE:-}" ]; then
    xcrun notarytool submit "$artifact" --keychain-profile "$APPLE_NOTARY_PROFILE" --wait
  elif [ -n "${APPLE_API_KEY_PATH:-}" ] && [ -n "${APPLE_API_KEY_ID:-}" ] && [ -n "${APPLE_API_ISSUER_ID:-}" ]; then
    xcrun notarytool submit "$artifact" \
      --key "$APPLE_API_KEY_PATH" \
      --key-id "$APPLE_API_KEY_ID" \
      --issuer "$APPLE_API_ISSUER_ID" \
      --wait
  else
    xcrun notarytool submit "$artifact" \
      --apple-id "$APPLE_ID" \
      --team-id "$APPLE_TEAM_ID" \
      --password "$APPLE_APP_SPECIFIC_PASSWORD" \
      --wait
  fi
}

# Sign inside-out without deprecated --deep flag
sign_bundle_inside_out() {
  local app_bundle="$1"
  local identity="$2"
  local sign_args=(--force)
  if [ "$identity" != "-" ]; then
    sign_args+=(--options runtime --timestamp)
  fi

  # 1. Sign any nested Mach-O libraries/frameworks/helpers first (innermost to outermost)
  while IFS= read -r -d '' nested; do
    if file "$nested" | grep -q "Mach-O"; then
      codesign "${sign_args[@]}" --sign "$identity" "$nested"
    fi
  done < <(find "$app_bundle/Contents" -mindepth 2 -type f ! -path "$app_bundle/Contents/MacOS/exis" -print0)

  # 2. Sign main executable with explicit entitlements
  codesign "${sign_args[@]}" --entitlements "$ENTITLEMENTS" --sign "$identity" "$app_bundle/Contents/MacOS/exis"

  # 3. Sign outer .app bundle with explicit entitlements (never --deep)
  codesign "${sign_args[@]}" --entitlements "$ENTITLEMENTS" --sign "$identity" "$app_bundle"
  codesign --verify --strict --verbose=2 "$app_bundle"
}

if [ "$REQUIRE_NOTARY" = "1" ]; then
  if [ -z "$SIGN_ID" ] || ! notary_configured; then
    echo "ERROR: EXIS_REQUIRE_NOTARIZATION=1 requires APPLE_SIGNING_IDENTITY and notarytool credentials." >&2
    exit 1
  fi
fi

echo "==> [1/6] Running Rust workspace fmt, unit tests & strict clippy audit..."
(cd "$ROOT_DIR" && cargo fmt --all -- --check && cargo test --locked --workspace && cargo clippy --locked --workspace --all-targets -- -D warnings)

echo "==> [2/6] Building EXIS.app bundle (zero-root mode; main binary only)..."
rm -rf "$ROOT_DIR/target/release/bundle/macos/$APP_NAME" "$TAURI_DIR/target/release/bundle/macos/$APP_NAME"
# Defer signing to step [3/6] inside-out flow so empty APPLE_SIGNING_IDENTITY never breaks tauri bundler.
# Remap build-machine home and workspace paths so local builds never embed `/Users/<name>` into binaries.
REMAP_FLAGS="--remap-path-prefix=${HOME}=/build --remap-path-prefix=${ROOT_DIR}=/src"
(cd "$APP_DIR" && env -u APPLE_SIGNING_IDENTITY RUSTFLAGS="${RUSTFLAGS:+${RUSTFLAGS} }${REMAP_FLAGS}" cargo tauri build --bundles app -- --bin exis)

if [ -d "$ROOT_DIR/target/release/bundle/macos/$APP_NAME" ]; then
  BUNDLE_APP="$ROOT_DIR/target/release/bundle/macos/$APP_NAME"
else
  BUNDLE_APP="$TAURI_DIR/target/release/bundle/macos/$APP_NAME"
fi

# Strip any non-main workspace binaries that cargo-tauri copies into Contents/MacOS before signing,
# then verify fail-closed that ONLY `exis` remains inside Contents/MacOS.
find "$BUNDLE_APP/Contents/MacOS" -mindepth 1 ! -name "exis" -delete
EXTRA_BINS="$(find "$BUNDLE_APP/Contents/MacOS" -mindepth 1 ! -name "exis" -print)"
if [ -n "$EXTRA_BINS" ]; then
  echo "ERROR: Unexpected extra binary in $BUNDLE_APP/Contents/MacOS: $EXTRA_BINS" >&2
  exit 1
fi

# Copy license & legal notices into EXIS.app BEFORE code signing so they are sealed by the signature
for doc in LICENSE THIRD_PARTY_LICENSES.md PRIVACY.md TERMS.md; do
  if [ ! -f "$ROOT_DIR/$doc" ]; then
    echo "ERROR: Missing required legal/license file: $ROOT_DIR/$doc" >&2
    exit 1
  fi
done
mkdir -p "$BUNDLE_APP/Contents/Resources"
cp "$ROOT_DIR/LICENSE" "$BUNDLE_APP/Contents/Resources/LICENSE"
cp "$ROOT_DIR/THIRD_PARTY_LICENSES.md" "$BUNDLE_APP/Contents/Resources/THIRD_PARTY_LICENSES.md"
cp "$ROOT_DIR/PRIVACY.md" "$BUNDLE_APP/Contents/Resources/PRIVACY.md"
cp "$ROOT_DIR/TERMS.md" "$BUNDLE_APP/Contents/Resources/TERMS.md"

echo "==> [3/6] Code signing $APP_NAME (inside-out)..."
if [ -n "$SIGN_ID" ]; then
  echo "Using Apple Developer ID identity with Hardened Runtime & secure timestamp."
  sign_bundle_inside_out "$BUNDLE_APP" "$SIGN_ID"
else
  echo "WARNING: APPLE_SIGNING_IDENTITY not set; producing local/CI ad-hoc signed build (not notarized)." >&2
  sign_bundle_inside_out "$BUNDLE_APP" "-"
fi

STAGE_DIR="$(mktemp -d)"
trap 'rm -rf "$STAGE_DIR"' EXIT

echo "==> [4/6] Notarizing & stapling $APP_NAME (when Developer ID + notary credentials are configured)..."
if [ -n "$SIGN_ID" ] && notary_configured; then
  NOTARY_ZIP="$STAGE_DIR/EXIS-app-notary.zip"
  ditto -c -k --keepParent "$BUNDLE_APP" "$NOTARY_ZIP"
  submit_notary "$NOTARY_ZIP"
  xcrun stapler staple "$BUNDLE_APP"
  xcrun stapler validate "$BUNDLE_APP"
  spctl --assess --type execute --verbose=4 "$BUNDLE_APP"
  rm -f "$NOTARY_ZIP"
else
  echo "Skipping app notarization/stapling (configure APPLE_SIGNING_IDENTITY + notarytool env vars to enable)."
fi

echo "==> [5/6] Packaging $DMG_NAME..."
rm -rf "$DIST_DIR" && mkdir -p "$DIST_DIR"
cp -R "$BUNDLE_APP" "$STAGE_DIR/$APP_NAME"
cp "$ROOT_DIR/LICENSE" "$STAGE_DIR/LICENSE"
cp "$ROOT_DIR/THIRD_PARTY_LICENSES.md" "$STAGE_DIR/THIRD_PARTY_LICENSES.md"
cp "$ROOT_DIR/PRIVACY.md" "$STAGE_DIR/PRIVACY.md"
cp "$ROOT_DIR/TERMS.md" "$STAGE_DIR/TERMS.md"
ln -s /Applications "$STAGE_DIR/Applications"
hdiutil create -volname "EXIS v${VERSION}" -srcfolder "$STAGE_DIR" -ov -format UDZO "$DIST_DIR/$DMG_NAME"

if [ -n "$SIGN_ID" ]; then
  codesign --force --timestamp --sign "$SIGN_ID" "$DIST_DIR/$DMG_NAME"
  codesign --verify --strict --verbose=2 "$DIST_DIR/$DMG_NAME"
  if notary_configured; then
    submit_notary "$DIST_DIR/$DMG_NAME"
    xcrun stapler staple "$DIST_DIR/$DMG_NAME"
    xcrun stapler validate "$DIST_DIR/$DMG_NAME"
  fi
fi

touch "$ROOT_DIR/target/.metadata_never_index" 2>/dev/null || true
rm -rf "$BUNDLE_APP"

echo "==> [6/6] Generating SHA-256 checksums..."
(cd "$DIST_DIR" && shasum -a 256 "$DMG_NAME" > SHA256SUMS.txt)
ls -lh "$DIST_DIR/$DMG_NAME"
cat "$DIST_DIR/SHA256SUMS.txt"
