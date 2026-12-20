# Security Policy

EXIS is designed around a **Zero-Root by Default** and **Zero-Telemetry** architecture.

## Privilege Boundary

| Mode | Root / `sudo` Required | Background Daemon | Network Access | Capabilities |
| :--- | :---: | :---: | :---: | :--- |
| **Default (Read-Only)** | **No** | **No** | Loopback `127.0.0.1` only | Unified Memory, Swap, AppleSMC/IOKit sensors, Local AI detection, Ollama tuning |
| **Optional Fan Control** | One-time explicit install | On-demand crash-safe watchdog only while manual RPM is active | **None** | Writes strictly allowlisted AppleSMC fan keys via `exis-fan-helper` |

## `exis-fan-helper` Security Architecture

Source code for direct audit: [`app/src-tauri/src/bin/fan_helper.rs`](app/src-tauri/src/bin/fan_helper.rs)

- **Strict AppleSMC Write Allowlist:** The helper can **only** write `F[0..3]Md`, `F[0..3]Tg`, `FS! `, and `Ftst`. Every other SMC key is rejected in code.
- **No Shell, No Network, No File I/O:** The binary makes direct IOKit `AppleSMC` calls only and is invoked with a cleared environment (`env_clear()`).
- **Fail-Closed Validation & Model-Specific Bounds:** Invalid arguments, unknown commands, out-of-range fan indices (`FNum`), or missing/corrupt hardware `F*Mn`/`F*Mx` limits abort immediately instead of falling back to arbitrary values. A hard `800 RPM` floor and hardware `max_rpm` ceiling are enforced.
- **Crash-Safe Watchdog (`SIGKILL` & Shutdown Safe):** Whenever manual RPM control is engaged, EXIS spawns `exis-fan-helper watch <EXIS_PID>`. The helper validates `getppid() == <EXIS_PID>` so arbitrary PIDs cannot be targeted. If EXIS crashes unexpectedly (`SIGKILL`) or macOS sends termination signals (`SIGTERM`/`SIGINT`/`SIGHUP`), the watchdog restores all fans to **macOS Automatic** within ~500 ms and exits.
- **Bundle-Locked Atomic Installation:** EXIS verifies that the bundled helper is a regular non-symlink file inside the app bundle, installs it atomically (`root:wheel`, `4755`) under `/Library/Application Support/EXIS/exis-fan-helper`, and verifies ownership/permissions via `symlink_metadata` before every invocation.

### One-Command Complete Removal of `exis-fan-helper`

```bash
sudo rm -f "/Library/Application Support/EXIS/exis-fan-helper"
sudo rmdir "/Library/Application Support/EXIS" 2>/dev/null || true
```

## Application Hardening

- **Strict CSP:** `tauri.conf.json` enforces `default-src 'none'`, `script-src 'self'`, `style-src 'self'`, `object-src 'none'`, and `frame-ancestors 'none'` with zero `unsafe-eval` and zero wildcard origins; all scripts and stylesheets are externalized (`style.css`, `app.js`). Attribute-level `script-src-attr` / `style-src-attr` allowances are scoped strictly to bundled local DOM attributes and scheduled for full `addEventListener` migration in v2.1.
- **Zero Telemetry:** EXIS makes zero external internet requests. Local AI discovery probes only `127.0.0.1`.
- **Automated Security Gates:** Every commit and pull request runs `cargo test` (including dedicated `exis-fan-helper` security tests), `cargo clippy --all-targets -- -D warnings`, `cargo audit` (RustSec CVE scan), and GitHub CodeQL static analysis.

## Verifying Release Provenance & Integrity

Starting with CI-built releases, artifacts include both `SHA256SUMS.txt` and GitHub SLSA Build Provenance attestations:

```bash
shasum -a 256 -c SHA256SUMS.txt
gh attestation verify EXIS-v*-AppleSilicon.dmg --repo mduhanfindikci/exis
```

## Reporting a Vulnerability

Please **do not** open public issues for security vulnerabilities or privilege bugs. Report them privately via [GitHub Security Advisories](https://github.com/mduhanfindikci/exis/security/advisories/new).
