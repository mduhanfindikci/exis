# EXIS Terms of Use & Hardware Safety Notice

**License:** MIT License (see [`LICENSE`](LICENSE) and [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md)).

## 1. Software Provided "AS IS"

EXIS is open-source macOS software licensed under the MIT License and provided "AS IS", without warranty of any kind, express or implied. You are solely responsible for how you configure and use the software on your Mac.

## 2. Zero-Root Hardware & Thermal Safety Disclosure

- **Read-Only Sensor Monitoring:** EXIS reads AppleSMC and IOKit temperature sensors and MacBook battery health in read-only mode without administrator privileges. Physical fan control remains managed automatically by macOS.
- **Legacy Fan Helper Recovery:** Legacy `setuid` fan helper installation and all manual `set`/`watch` write commands are permanently disabled. If an older setuid helper binary exists on disk from a prior release, EXIS offers only **Restore Automatic** and explicitly confirmed **Remove Legacy Helper**.

## 3. File Cleanup, Model Deletion & Configuration Changes

- EXIS never terminates background applications, deletes local AI models, or cleans caches without explicit user confirmation.
- Storage and application leftover cleanup is validated by `PathGuard` (allowlisted `$HOME` roots, `canonicalize()`, symlink rejection) and moves items **only to macOS Trash**.
- Default model deletion uses **Safe Mode** (Ollama `/api/delete` or macOS Trash). Permanent clean deletion requires explicit double confirmation and automatically preserves shared model blobs referenced by other installed models (`ref_count > 1`).
- Ollama and `LaunchAgents` configuration changes always create a `0700` SHA-256 backup snapshot, preview the Old → New diff where applicable, write atomically via `rename()`, and support one-click rollback under **System → Backups & Rollback**.
