# Changelog




## [2.3.0] - 2026-12-21

### Telemetry & Release Automation
- Added non-privileged Apple Silicon GPU telemetry (`gpu_model`, `gpu_utilization_pct`, `gpu_vram_used_bytes`) via `ioreg` `AGXAccelerator` to `SystemSnapshot`.
- Added automated `update-homebrew` job to `release.yml` gated on `HOMEBREW_TAP_TOKEN` for `v*` tags.

## [2.2.0] - 2026-12-21

### Dependencies & Reliability
- Migrated local HTTP probing (`Ollama` & `LM Studio`) from `ureq 2.x` to `ureq 3.x` with `Agent::config_builder().timeout_global(...)` and explicit `Body::read_to_string()`.
- Upgraded `sysinfo` from `0.33` to `0.40.x` with `Result`-safe initialization and disk iteration, reducing lockfile footprint and improving macOS memory reporting accuracy.
- Updated GitHub Actions toolchain (`actions/checkout` v7, `actions/cache` v6, `actions/attest-build-provenance` v4) and raised macOS CI timeout for cold Rust builds.
- Removed temporary Dependabot `semver-major` ignore rules for `ureq` and `sysinfo`.

## [2.1.0] - 2026-12-21

### Hardware Safety & Reliability
- Added fail-closed `SensorFault` protection: if CPU/GPU or curve target sensors are missing, stale, or out of valid bounds (`1..=130°C`), EXIS immediately restores macOS Automatic fan control and displays a clear warning banner instead of holding manual RPM or falling back to `0°C`/`50°C`.
- Added per-fan independent RPM boundary scaling across multi-fan Macs during thermal guard ramping and 100°C emergency lock.
- Surfaced fan helper execution errors (`HelperError`) with automatic fallback to macOS Automatic and visible UI alerting.
- Added 6 failure-injection and multi-fan Rust unit tests (21 unit tests total).

### Security & Performance
- Eliminated DOM-XSS surface in dynamic HTML rendering (`data-action` event delegation) and removed all inline `on*=` handlers and HTML `style=` attributes.
- Hardened Tauri CSP by removing `unsafe-inline` completely and adding `object-src 'none'`, `base-uri 'none'`, and `frame-ancestors 'none'`.
- Replaced per-snapshot `System::new_all()` + 120ms sleep with a persistent `OnceLock<Mutex<System>>` sampler.
- Added fail-closed single-source-of-truth version validation in `build-exis.sh`, `cargo-deny` policy, and CI CSP/version guard workflow.

## [2.0.1] - 2026-12-20

### Security
- **Crash-Safe Fan Watchdog:** Added on-demand `exis-fan-helper watch <ppid>` watchdog with strict `getppid()` verification that restores all fans to **macOS Automatic** within ~500 ms even on `SIGKILL` or system shutdown.
- **Strict AppleSMC Write Allowlist:** Locked `exis-fan-helper` writes in code to `F[0..3]Md`, `F[0..3]Tg`, `FS! `, and `Ftst` only; added fail-closed CLI parsing and model-specific `F*Mn`/`F*Mx` RPM bounds validation.
- **TOCTOU & Symlink Hardening:** Switched helper verification to `symlink_metadata`, cleared child environments (`env_clear()`), and moved helper installation to an atomic root temp-file swap.
- **Automated Security Gates:** Added `cargo-audit` (RustSec CVE scan), GitHub CodeQL v4 static analysis, and SLSA Build Provenance attestations for CI-built releases.

### Added
- `scripts/verify-telemetry.sh`: Zero-root native macOS `sysctl`/`vm_stat` cross-check script.
- `COMPATIBILITY.md`: Transparent Apple Silicon hardware verification matrix (M1–M4).

All notable changes to EXIS are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.0.0] - 2026-12-20

### Added
- Rebranded application to **EXIS** with custom macOS squircle `.icns` icon and monochrome Retina template menu bar icon.
- **3-Stage Soft Thermal Guard** with selectable thresholds (`95°C` Soft / `90°C` Balanced / `98°C` Late), gradual `+300 RPM` ramp, `2000 RPM` equilibrium floor, and mandatory `100°C` hardware emergency lock.
- Exclusive single-choice **Auto-Switch Rule** (`Off` / `Local AI Load` / `Heavy Load`) and collapsible read-only Cockpit fan overview.
- Strict Content Security Policy (CSP) with externalized `style.css` and `app.js` assets.
- Bundle-locked `exis-fan-helper` installation verification and 8 Rust unit tests covering security allowlists and thermal state transitions.
- Official Homebrew Cask tap (`mduhanfindikci/tap/exis`) and automated `build-exis.sh` DMG packager with SHA-256 checksums.

### Changed
- Full English and Turkish localization across all 6 tabs and native macOS menus.
- Graceful adaptation for fanless Apple Silicon Macs (read-only zero-fan mode).
