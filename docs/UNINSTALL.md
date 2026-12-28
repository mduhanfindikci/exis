# EXIS — Zero-Leftover Uninstall Guide

Every file and directory managed by EXIS is defined in a single source of truth: [`crates/exis-macos/src/paths.rs`](../crates/exis-macos/src/paths.rs) (`ExisPaths`).

## 1. In-App Zero-Leftover Uninstaller (Recommended)

1. Open **Cleanup → Completely Uninstall EXIS → Preview Removal...** (`Temizlik → EXIS'i Tamamen Kaldır → Kaldırma Önizlemesi...`).
2. Review the transparent three-step summary:
   - **Step 1 (Optional, enabled by default):** Restores any Ollama/AI configuration files edited by EXIS back to their SHA-256 verified original backups.
   - **Step 2 (Protected User AI Data):** Your local model directories (`~/.ollama`, `~/.lmstudio`, `~/.cache/huggingface`, `~/Models`, `~/jan`) are listed separately as **Protected** and are **never deleted** by the EXIS uninstaller.
   - **Step 3 (EXIS-Owned Locations):** Removes all EXIS files listed below and reports every removed path.

## 2. Complete `ExisPaths` Location Table

| Path | Description |
| :--- | :--- |
| `~/.config/exis/` | EXIS configuration (`config.json`) |
| `~/.config/localai-guard/` | Legacy config directory (if present) |
| `~/Library/Application Support/com.mduhanfindikci.exis/` | `0700` configuration backups (`backups/`) and rollback journal (`journal.jsonl`) |
| `~/Library/Preferences/com.mduhanfindikci.exis.plist` | macOS preferences plist (if present) |
| `~/Library/Caches/com.mduhanfindikci.exis/` | WebKit / application cache |
| `~/Library/Logs/EXIS/` | Local application logs (if present) |
| `~/Library/LaunchAgents/com.mduhanfindikci.exis.plist` | Login item plist (if enabled) |
| Keychain service `com.mduhanfindikci.exis` | Local generic keychain item (if present) |
| `/Applications/EXIS.app` | Moved to macOS Trash only if explicitly selected |
| `/Library/Application Support/EXIS/exis-fan-helper` | Legacy helper (if present on disk; requires explicit admin confirmation) |

## 3. CLI Clean Uninstall Script

To preview or run user-level removal from Terminal:

```bash
./scripts/uninstall-exis.sh --dry-run
./scripts/uninstall-exis.sh
```
