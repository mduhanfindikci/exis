# Changelog




## [2.4.2] - 2026-12-23

### Thermal, Hardware & Watchdog Safety
- Preserved multi-fan `FS!` manual control bitmasks during `set` and single-fan `auto` restores (clearing `Ftst` only when the resulting mask is zero).
- Enforced fail-closed `FNum` validation in `exis-fan-helper set`, wrapped AppleSMC handles in RAII `SmcConn` (`Drop`), and added null-pointer guards across CoreFoundation `IOHID` / `CFRelease` paths.
- Added lock-free bounded watchdog reaping (closing stdin first for clean `POLLHUP` exit on `setuid root` helper) and hooked `tauri::RunEvent::Exit` to restore fans to macOS Automatic immediately on `Cmd+Q`, Dock Quit, and logout.

### Security & Reliability Hardening
- Fixed a policy scanner blind spot in unit tests and `policy-check.yml` so the entire production body of `src/main.rs` is scanned (39/39 tests passing).
- Hardened local AI HTTP probes in `src/ai.rs` with `max_redirects(0)`, `proxy(None)`, and 512 KB bounded body reads.
- Tightened atomic config persistence (`create_new(true)` + Unix `0600`), added XML escaping and atomic writes for LaunchAgent plists, and reaped detached helper subprocesses.

## [2.4.1] - 2026-12-23

### Security & Reliability Hardening (P1)
- Pinned all 30+ backend `Command::new` invocations and privileged `osascript` install/uninstall shell binaries to SIP-protected absolute paths (`/bin`, `/usr/bin`, `/usr/sbin`) to eliminate PATH hijacking exposure.
- Removed all remaining production `.unwrap()` / `.expect()` panic points across Rust modules (including `mac_hw` FFI strings via compile-time `c"..."` literals and self-healing `Mutex<Option<System>>` in `system.rs`), enforced by automated unit tests (34/34) and Ubuntu CI policy checks.
- Hardened frontend polling (`refreshInFlight` overlap guard) and wrapped all Tauri `invoke()` IPC calls against unhandled promise rejections.

### Architecture & Release Automation
- Modularized `src/main.rs` (3,240 → 719 lines) into dedicated `ai`, `commands`, `config`, `gpu`, `mac_hw`, `models`, `system`, and `thermal` modules with zero behavior changes.
- Moved `release.yml` Homebrew Cask PR automation to `ubuntu-latest` with `sha256sum`, `gh attestation verify` (SLSA Build Provenance), and `ruby -c` validation to eliminate macOS runner queue timeouts.

## [2.4.0] - 2026-12-22

### Release Integrity Notice
- Historical tags `v2.2.0` and `v2.3.0` remain immutable, but were tagged before PR #7 (`sysinfo 0.40` / `ureq 3.x`) and PR #8 (Apple Silicon GPU telemetry & Homebrew automation) were merged into `main`. `v2.4.0` is the first verified release tag containing all of those changes plus the P0 hardware safety fixes below.

### Hardware & Thermal Safety (P0)
- Decoupled an independent 1s monotonic Thermal Safety Controller thread from UI `refresh_secs` (2–60s) and local AI HTTP I/O; removed silent `System::new()` loop exit.
- Added stdin-pipe `poll(2)` heartbeat/lease monitoring (`exis-fan-helper watch <ppid> [timeout_ms]`) so stalled thermal threads restore all fans to macOS Automatic within 10s.
- Replaced permissive `any_ok || fs_ok` fan restoration with per-fan AppleSMC read-back verification (`F*Md == 0` / `FS!`) and fail-closed `FNum` handling.
- Blocked watchdog shutdown and `exis-fan-helper` uninstallation if automatic fan restoration cannot be verified across all fans.

### Telemetry, Reliability & Release Automation
- Included hardened Apple Silicon GPU telemetry (`ioreg` `AGXAccelerator` strict parser, 500 ms timeout, 5s TTL cache, `gpu_unified_mem_bytes`, `gpu_updated_at_epoch`, and honest `—` fallback).
- Mapped unreadable `kern.memorystatus_vm_pressure_level` values to `Unknown` / `Bilinmiyor` instead of `Normal`.
- Switched `AppConfig::save()` to atomic temp-file + `sync_all()` + `rename()` returning `Result`, surfaced save/helper errors in UI, verified AI ports via HTTP health endpoints, and checked `launchctl print-disabled`.
- Enforced `--locked` Cargo builds in CI and `build-exis.sh`, updated `README.md` to `releases/latest`, updated `SECURITY.md`, and enabled PR-based `update-homebrew` Cask automation.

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
