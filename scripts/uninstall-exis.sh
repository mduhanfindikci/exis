#!/usr/bin/env bash
set -euo pipefail

# EXIS Clean Uninstall Helper (Zero-Root User Data Removal)
# Never invokes sudo automatically. Use --dry-run to preview actions, --yes to skip prompt.

DRY_RUN=0
ASSUME_YES=0
for arg in "$@"; do
  case "$arg" in
    --dry-run) DRY_RUN=1 ;;
    --yes|-y) ASSUME_YES=1 ;;
    -h|--help)
      echo "Usage: $0 [--dry-run] [--yes]"
      exit 0
      ;;
    *)
      echo "Unknown option: $arg" >&2
      exit 1
      ;;
  esac
done

PLIST="$HOME/Library/LaunchAgents/com.mduhanfindikci.exis.plist"
CFG_DIR="$HOME/.config/exis"
LEGACY_CFG_DIR="$HOME/.config/localai-guard"
APP_PATH="/Applications/EXIS.app"
LEGACY_HELPER="/Library/Application Support/EXIS/exis-fan-helper"
UID_NUM="$(/usr/bin/id -u)"

echo "=== EXIS Clean Uninstall ==="
echo "Targets to remove (if present):"
echo "  - Running EXIS app process"
echo "  - $PLIST"
echo "  - $CFG_DIR"
echo "  - $LEGACY_CFG_DIR"
echo "  - $APP_PATH (if writable without root)"

if [ "$DRY_RUN" = "1" ]; then
  echo ""
  echo "[dry-run] No files were modified."
  if [ -e "$LEGACY_HELPER" ]; then
    echo "[dry-run] Legacy root fan helper detected at: $LEGACY_HELPER"
    echo "          Manual removal requires admin privileges:"
    echo "          sudo rm -f \"$LEGACY_HELPER\" && sudo rmdir \"/Library/Application Support/EXIS\" 2>/dev/null || true"
  fi
  exit 0
fi

if [ "$ASSUME_YES" != "1" ]; then
  printf "Proceed with removing EXIS app & local settings? [y/N]: "
  read -r reply
  case "$reply" in
    y|Y|yes|YES) ;;
    *) echo "Cancelled."; exit 0 ;;
  esac
fi

/usr/bin/osascript -e 'tell application "EXIS" to quit' >/dev/null 2>&1 || true
/bin/sleep 1

if [ -f "$PLIST" ]; then
  /bin/launchctl bootout "gui/${UID_NUM}" "$PLIST" >/dev/null 2>&1 || true
  /bin/rm -f "$PLIST"
  echo "Removed: $PLIST"
fi

if [ -d "$CFG_DIR" ]; then
  /bin/rm -rf "$CFG_DIR"
  echo "Removed: $CFG_DIR"
fi

if [ -d "$LEGACY_CFG_DIR" ]; then
  /bin/rm -rf "$LEGACY_CFG_DIR"
  echo "Removed: $LEGACY_CFG_DIR"
fi

if [ -d "$APP_PATH" ]; then
  if [ -w "$(dirname "$APP_PATH")" ] || [ -w "$APP_PATH" ]; then
    /bin/rm -rf "$APP_PATH"
    echo "Removed: $APP_PATH"
  else
    echo "Note: $APP_PATH requires administrator permission to remove manually."
  fi
fi

if [ -e "$LEGACY_HELPER" ]; then
  echo ""
  echo "Legacy root fan helper still exists at: $LEGACY_HELPER"
  echo "Run these commands manually to remove it completely:"
  echo "  sudo rm -f \"$LEGACY_HELPER\""
  echo "  sudo rmdir \"/Library/Application Support/EXIS\" 2>/dev/null || true"
fi

echo "EXIS user-level uninstall complete."
