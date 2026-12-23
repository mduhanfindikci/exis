# Security Policy

EXIS is designed around a **Zero-Root by Default** and **Zero-Telemetry** architecture.

## Privilege Boundary

| Mode | Root / `sudo` Required | Background Daemon | Network Access | Capabilities |
| :--- | :---: | :---: | :---: | :--- |
| **Default (Read-Only)** | **No** | **No** | Loopback `127.0.0.1` only | Unified Memory, Swap, AppleSMC/IOKit sensors, Local AI detection, Ollama tuning (with plist backup/restore) |
| **Optional Fan Control** | One-time Admin Prompt | On-demand crash-safe watchdog only while manual RPM is active | **None** | `auto`, `auto-all`, `set <0..3> <rpm>`, `watch <ppid> <ms>` via minimal `/Library/Application Support/EXIS/exis-fan-helper` (`root:staff`, `4750`) |

## `exis-fan-helper` Hardening & Future `SMAppService` Roadmap

Source code: [`app/src-tauri/src/bin/fan_helper.rs`](app/src-tauri/src/bin/fan_helper.rs)

- **Explicit Opt-In & Risk Consent:** Fan control starts disabled (Read-Only). Enabling it requires explicitly checking the hardware risk acknowledgment (`TERMS.md`) and authenticating with macOS administrator credentials.
- **Pre-Elevation Verification & Restricted Permissions:** Before elevation, EXIS verifies the bundled helper is a regular non-symlink file inside the app bundle and passes `codesign --verify --strict`. It is installed atomically as `root:staff` mode `4750` (world read/execute removed; directory `root:wheel` `755`). Outdated or legacy `4755` helpers trigger a startup banner prompting one-click update or removal.
- **Strict Hardware Safety Guardrails:**
  - Strict SMC key allowlist (`F[0..3]Md`, `F[0..3]Tg`, `FS! `, `Ftst`) and runtime command allowlist (`auto-all`, `auto <0..3>`, `set <0..3> <800..=10000>`).
  - Hardware `F*Mn`/`F*Mx` RPM bounds enforced inside the helper itself.
  - Soft Thermal Guard, 100°C emergency lock, crash-safe parent-PID/heartbeat watchdog (`watch`), and automatic restoration to macOS Automatic on app exit or uninstall.
- **Known Limitation & Planned Upgrade (Pending Apple Developer ID):** Because this open-source release is currently distributed without a paid Apple Developer ID certificate, local fan writes use a `4750 root:staff` setuid helper rather than a signed `SMAppService` LaunchDaemon + XPC service with cryptographic Team ID caller verification. On shared multi-user Macs where other users belong to the `staff` group, prefer Read-Only mode or uninstall the helper. Once an Apple Developer ID is provisioned, `exis-fan-helper` will migrate to a notarized `SMAppService` LaunchDaemon + `NSXPCListener` enforcing `audit_token_t` + `TeamIdentifier` + Hardened Runtime checks.

### One-Command Complete Removal of `exis-fan-helper`

Fans can be restored to macOS Automatic and the helper removed via **Fan Control → Remove Helper**, or manually:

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
