#!/bin/bash
set -e

APP_NAME="LocalAI Guard"
BIN_NAME="localai-guard"
VERSION="0.5.0"
APP_BUNDLE="/Applications/${APP_NAME}.app"
ICONSET_DIR="/tmp/${BIN_NAME}.iconset"
BASE_PNG="/tmp/${BIN_NAME}_512.png"

echo "1/5 Rust release derleniyor..."
cargo build --release

echo "2/5 Özel macOS uygulama simgesi (AppIcon.icns) üretiliyor..."
python3 - << 'PY'
import math, struct, zlib

W = H = 512
rows = []
cx = cy = W / 2.0

def clamp(v):
    return max(0, min(255, int(v)))

for y in range(H):
    row = bytearray([0])
    ny = (y - cy) / (H / 2.0)
    for x in range(W):
        nx = (x - cx) / (W / 2.0)
        # macOS squircle-like rounded box SDF
        ax, ay = abs(nx), abs(ny)
        rx, ry = max(ax - 0.68, 0.0), max(ay - 0.68, 0.0)
        dist_corner = math.hypot(rx, ry)
        if dist_corner > 0.28:
            row.extend((0, 0, 0, 0))
            continue

        # Smooth anti-aliased edge
        alpha = 255 if dist_corner < 0.265 else clamp((0.28 - dist_corner) / 0.015 * 255)

        # Deep space indigo-to-navy gradient
        t = (x + y) / (2.0 * W)
        r = 16 + 24 * t
        g = 22 + 28 * (1.0 - t)
        b = 58 + 75 * (1.0 - t)

        # Glowing cyan/emerald ring
        rad = math.hypot(nx, ny)
        ring = abs(rad - 0.56)
        if ring < 0.075:
            glow = max(0.0, 1.0 - ring / 0.075) ** 1.6
            r += 25 * glow
            g += 215 * glow
            b += 190 * glow

        # Inner subtle radial glow
        if rad < 0.52:
            ig = (1.0 - rad / 0.52) * 0.22
            r += 20 * ig
            g += 140 * ig
            b += 220 * ig

        # Crisp lightning bolt silhouette in center
        in_bolt = False
        if -0.36 <= ny <= 0.03:
            # Upper triangle/parallelogram of bolt
            left = -0.02 - (ny + 0.36) * 0.52
            right = 0.16 - (ny + 0.36) * 0.25
            if left <= nx <= right:
                in_bolt = True
        if -0.05 <= ny <= 0.38:
            # Lower shard of bolt
            left = -0.14 + (ny + 0.05) * 0.30
            right = 0.22 - (ny + 0.05) * 0.62
            if left <= nx <= right:
                in_bolt = True

        if in_bolt:
            r, g, b = 248, 252, 255

        row.extend((clamp(r), clamp(g), clamp(b), alpha))
    rows.append(bytes(row))

def png_chunk(tag, data):
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xffffffff)

raw = b"".join(rows)
ihdr = struct.pack(">IIBBBBB", W, H, 8, 6, 0, 0, 0)
png = b"\x89PNG\r\n\x1a\n" + png_chunk(b"IHDR", ihdr) + png_chunk(b"IDAT", zlib.compress(raw, 6)) + png_chunk(b"IEND", b"")
with open("/tmp/localai-guard_512.png", "wb") as f:
    f.write(png)
PY

rm -rf "$ICONSET_DIR"
mkdir -p "$ICONSET_DIR"
for sz in 16 32 64 128 256 512; do
    sips -z $sz $sz "$BASE_PNG" --out "${ICONSET_DIR}/icon_${sz}x${sz}.png" >/dev/null
    sz2=$((sz * 2))
    if [ $sz2 -le 512 ]; then
        sips -z $sz2 $sz2 "$BASE_PNG" --out "${ICONSET_DIR}/icon_${sz}x${sz}@2x.png" >/dev/null
    fi
done
cp "$BASE_PNG" "${ICONSET_DIR}/icon_512x512@2x.png"
iconutil -c icns "$ICONSET_DIR" -o "/tmp/AppIcon.icns"

echo "3/5 /Applications/${APP_NAME}.app paketi kuruluyor..."
pkill -x "$BIN_NAME" 2>/dev/null || true
rm -rf "$APP_BUNDLE"
mkdir -p "${APP_BUNDLE}/Contents/MacOS" "${APP_BUNDLE}/Contents/Resources"
cp "target/release/${BIN_NAME}" "${APP_BUNDLE}/Contents/MacOS/${BIN_NAME}"
chmod +x "${APP_BUNDLE}/Contents/MacOS/${BIN_NAME}"
cp "/tmp/AppIcon.icns" "${APP_BUNDLE}/Contents/Resources/AppIcon.icns"

cat << PLIST > "${APP_BUNDLE}/Contents/Info.plist"
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>${APP_NAME}</string>
    <key>CFBundleDisplayName</key>
    <string>${APP_NAME}</string>
    <key>CFBundleIdentifier</key>
    <string>com.mduhanfindikci.localai-guard</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleExecutable</key>
    <string>${BIN_NAME}</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>LSMinimumSystemVersion</key>
    <string>12.0</string>
    <key>LSUIElement</key>
    <true/>
</dict>
</plist>
PLIST

# Also refresh CLI binary & Desktop shortcut
cp "target/release/${BIN_NAME}" "$HOME/.cargo/bin/${BIN_NAME}" 2>/dev/null || true
ln -sfn "$APP_BUNDLE" "$HOME/Desktop/${APP_NAME}.app"

echo "4/5 Dağıtım için sürükle-bırak .dmg oluşturuluyor..."
DMG_STAGE="/tmp/localai-guard-dmg"
DMG_OUT="$HOME/Desktop/LocalAI-Guard-v${VERSION}-AppleSilicon.dmg"
rm -rf "$DMG_STAGE" "$DMG_OUT"
mkdir -p "$DMG_STAGE"
cp -R "$APP_BUNDLE" "$DMG_STAGE/"
ln -s /Applications "$DMG_STAGE/Applications"
hdiutil create -volname "${APP_NAME} v${VERSION}" -srcfolder "$DMG_STAGE" -ov -format UDZO "$DMG_OUT" >/dev/null
rm -rf "$DMG_STAGE" "$ICONSET_DIR" "$BASE_PNG" "/tmp/AppIcon.icns"

echo "5/5 Uygulama başlatılıyor..."
open "$APP_BUNDLE"
echo "✅ Bitti!"
echo "   Uygulama : $APP_BUNDLE"
echo "   Masaüstü : $HOME/Desktop/${APP_NAME}.app"
echo "   DMG Paket: $DMG_OUT"
