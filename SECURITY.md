# Security Policy

EXIS is designed around a **Zero-Root by Default** and **Zero-Telemetry** architecture.

## Privilege Boundary

| Mode | Root / `sudo` Required | Background Daemon | Network Access | Capabilities |
| :--- | :---: | :---: | :---: | :--- |
| **Default (Read-Only — Current Release)** | **No** | **No** | Loopback `127.0.0.1` only | Unified Memory, Swap, AppleSMC/IOKit sensors, Local AI detection, Ollama tuning |
| **Fan Write Control (Disabled — Pending Developer ID)** | Disabled | Planned: `SMAppService` LaunchDaemon + XPC | **None** | Disabled until Developer ID signed `SMAppService` daemon with XPC Team ID caller verification ships |

## Legacy `exis-fan-helper` Security Hold & Permanent Architecture

Source code retained for audit/migration: [`app/src-tauri/src/bin/fan_helper.rs`](app/src-tauri/src/bin/fan_helper.rs)

- **Why Legacy `setuid root` (`4755`) Installation Is Disabled:**
  1. A `setuid root` binary on disk can be invoked by any local process without cryptographic caller authentication.
  2. Elevating a binary from a user-writable `.app` bundle to `root:wheel` without Developer ID signature and Team ID verification violates macOS privilege-separation standards.
- **Preserved Removal Path:** Existing installations of `/Library/Application Support/EXIS/exis-fan-helper` can still restore all fans to macOS Automatic and be uninstalled directly via **Fan Control → Remove Helper** or the command below.
- **Permanent Architecture (Required Before Re-Enabling Fan Writes):**
  1. Enroll in Apple Developer Program (Developer ID Application + Notarization).
  2. Replace the `setuid` CLI with a blessed `SMAppService` privileged LaunchDaemon exposing a private Mach `NSXPCListener`.
  3. Validate every XPC client connection via `audit_token_t` + `SecCodeCopyGuestWithAttributes` + `SecCodeCheckValidity` enforcing exact `TeamIdentifier`, bundle identifier (`com.mduhanfindikci.exis`), and Hardened Runtime flags (`CS_HARD | CS_KILL | CS_RUNTIME`).
  4. Keep the existing strict SMC key allowlist (`F[0..3]Md`, `F[0..3]Tg`, `FS! `, `Ftst`), hardware `F*Mn`/`F*Mx` bounds, and crash-safe watchdog restoration.

### One-Command Complete Removal of Legacy `exis-fan-helper`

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
