#!/bin/bash
set -e

APP_NAME="LocalAI Guard"
VERSION="1.2.0"
ROOT_DIR="$HOME/Projeler/localai-guard"
V1_DIR="$ROOT_DIR/v1-popover"
TAURI_DIR="$V1_DIR/src-tauri"
BUILT_APP="$TAURI_DIR/target/release/bundle/macos/${APP_NAME}.app"
INSTALL_APP="/Applications/${APP_NAME}.app"
DMG_STAGE="/tmp/localai-guard-v12-dmg"
DMG_OUT="$HOME/Desktop/LocalAI-Guard-v${VERSION}-AppleSilicon.dmg"

echo "1/5 Fan yardımcısı (release) derleniyor..."
cd "$TAURI_DIR"
cargo build --release --bin localai-fan-helper

echo "2/5 LocalAI Guard v${VERSION} (.app) derleniyor..."
cd "$V1_DIR"
cargo tauri build --bundles app

echo "3/5 Fan yardımcısı .app paketine gömülüyor ve imzalanıyor..."
cp "$TAURI_DIR/target/release/localai-fan-helper" "${BUILT_APP}/Contents/MacOS/localai-fan-helper"
chmod 755 "${BUILT_APP}/Contents/MacOS/localai-fan-helper"
codesign --force --deep --sign - "${BUILT_APP}"

echo "4/5 /Applications ve Masaüstü kısayolu güncelleniyor..."
pkill -x "localai-guard-app" 2>/dev/null || true
pkill -x "localai-guard" 2>/dev/null || true
rm -rf "$INSTALL_APP"
cp -R "$BUILT_APP" "$INSTALL_APP"
ln -sfn "$INSTALL_APP" "$HOME/Desktop/${APP_NAME}.app"

echo "5/5 Dağıtım paketi (.dmg) oluşturuluyor..."
rm -rf "$DMG_STAGE" "$DMG_OUT"
mkdir -p "$DMG_STAGE"
cp -R "$INSTALL_APP" "$DMG_STAGE/"
ln -s /Applications "$DMG_STAGE/Applications"
hdiutil create -volname "${APP_NAME} v${VERSION}" -srcfolder "$DMG_STAGE" -ov -format UDZO "$DMG_OUT" >/dev/null
rm -rf "$DMG_STAGE"

echo "Uygulama başlatılıyor..."
open "$INSTALL_APP"
echo ""
echo "Tamamlandı:"
echo "  Uygulama : $INSTALL_APP"
echo "  DMG Paket: $DMG_OUT"
