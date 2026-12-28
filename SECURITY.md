# Security Policy

EXIS is designed around a **Zero-Root by Default** and **Zero-Telemetry** architecture.

## Privilege Boundary

| Mode | Root / `sudo` Required | Background Daemon | Network Access | Capabilities |
| :--- | :---: | :---: | :---: | :--- |
| **Default (Read-Only — Active)** | **No** | **No** | Loopback `127.0.0.1` only | Unified Memory, Swap, AppleSMC/IOKit sensors, Local AI detection, Ollama tuning (with plist backup/restore) |
| **Fan Write Control (Disabled — Security Hold)** | Disabled | Planned: `SMAppService` LaunchDaemon + XPC | **None** | Disabled fail-closed across all layers until Developer ID signed `SMAppService` + XPC daemon with Team ID & Bundle ID verification ships |

## Legacy `setuid` Fan Helper Hold & Recovery Policy

- **Why Legacy `setuid root` (`4750` / `4755`) Is Disabled:**
  1. On macOS every standard user belongs to the `staff` group (`gid 20`), so a `4750 root:staff` setuid binary still allows any local process to invoke privileged actions without cryptographic caller identity.
  2. Elevating a binary from a user-writable `.app` bundle via `osascript` without `-R` Team ID + Bundle ID verification introduces a TOCTOU race and accepts ad-hoc signatures.
- **Multi-Layer Shutdown:** Helper installation (`install_fan_helper`) and all `set`/`watch` write paths are disabled fail-closed across UI, Tauri IPC, Rust services, the `exis-fan-helper` binary, and `build-exis.sh` (the binary is no longer bundled inside `EXIS.app`).
- **Legacy Installation Audit & Safe Recovery:** On startup and across all views (via the top security banner), EXIS inspects `/Library/Application Support/EXIS/exis-fan-helper` with `lstat`/`symlink_metadata` (owner UID/GID, octal permissions, symlink status). If a legacy helper exists on disk, EXIS displays a security alert with strictly two recovery actions:
  1. **Restore Automatic** (`auto-all` / `auto <idx>` only — refused if symlinked or tampered)
  2. **Remove Legacy Helper** (verified literal path, explicit confirmation dialog, restores Automatic first when safe)
- **Permanent Architecture RFC:** See [`docs/SECURITY_DAEMON_RFC.md`](docs/SECURITY_DAEMON_RFC.md) for the Apple Developer ID `SMAppService` LaunchDaemon + XPC design using kernel-enforced code-signing requirements (`NSXPCListener.setConnectionCodeSigningRequirement(_:)` / `xpc_connection_set_peer_code_signing_requirement`, never PID).

### One-Command Manual Removal of Legacy `exis-fan-helper`

```bash
sudo rm -f "/Library/Application Support/EXIS/exis-fan-helper"
sudo rmdir "/Library/Application Support/EXIS" 2>/dev/null || true
```

## Application Hardening

- **Strict CSP:** `tauri.conf.json` enforces `default-src 'none'`, `script-src 'self'`, `style-src 'self'`, `object-src 'none'`, `base-uri 'none'`, and `frame-ancestors 'none'` with zero `unsafe-inline`, zero `unsafe-eval`, and zero wildcard origins; all scripts and stylesheets are externalized (`style.css`, `app.js`) with event delegation and zero inline `on*=` or `style=` attributes.
- **Zero Telemetry:** EXIS makes zero external internet requests. Local AI discovery probes only `127.0.0.1`.
- **Automated Security Gates:** Every commit and pull request runs `cargo test` (including dedicated `exis-fan-helper` security tests), `cargo clippy --all-targets -- -D warnings`, `cargo audit` (RustSec CVE scan), and GitHub CodeQL static analysis.

## Signed Updater Policy

EXIS intentionally does **not** ship an unsigned auto-updater. Automatic updates will only be enabled once:
1. Release artifacts are signed with an Apple **Developer ID Application** certificate and notarized via `notarytool`.
2. Update manifests and bundles are cryptographically verified via Tauri v2's `tauri-plugin-updater` using an offline **Ed25519 (minisign)** public key pinned inside the signed binary.

Until then, verify every manual download using `SHA256SUMS.txt` and GitHub SLSA Build Provenance attestations below.

## Verifying Release Provenance & Integrity

Starting with CI-built releases, artifacts include both `SHA256SUMS.txt` and GitHub SLSA Build Provenance attestations:

```bash
shasum -a 256 -c SHA256SUMS.txt
gh attestation verify EXIS-v*-AppleSilicon.dmg --repo mduhanfindikci/exis
```

## Reporting a Vulnerability

Please **do not** open public issues for security vulnerabilities or privilege bugs. Report them privately via [GitHub Security Advisories](https://github.com/mduhanfindikci/exis/security/advisories/new).
