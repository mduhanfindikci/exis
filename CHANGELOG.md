# Changelog

All notable changes to EXIS are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.6.1] - 2026-12-30

### Security
- **Loopback HTTP & Client Bounds (`exis-core::net`):** Centralized loopback-only HTTP URL validation (`127.0.0.1`, `localhost`, `[::1]`) and hardened local HTTP clients (`max_redirects(0)`, `proxy(None)`, and bounded response body reads: `4 MiB` in `exis-bench`, `1 MiB` in `exis-providers`, and `512 KiB` in Tauri commands).
- **Scoped Model Directories, App Quit Allowlist & Release Path Remapping:** Scoped custom `extra_model_dirs` scanning to canonical non-symlink directories inside `$HOME`, strictly allowlisted `quit_gui_app` against AppleScript injection payloads, and remapped release build source paths (`--remap-path-prefix`) in `build-exis.sh`.

### Fixed
- **Atomic Transactions, Mode Preservation & `launchctl` Rollback Resync:** Added a monotonic sequence counter to `tx_id`, backup filenames, and atomic temp files to prevent same-second `EEXIST` collisions; recorded and restored pre-existing Unix permissions (`pre_mode`, defaulting sensitive JSON files to `0o600`); populated full reverted diffs on user rollbacks; and resynchronized `/bin/launchctl` on `launch-agents-state.json` rollback and zero-leftover uninstall without restarting Ollama unnecessarily (strictly scoped to the real user `$HOME`).
- **Telemetry Sparklines & Async Render Ordering:** Unified periodic background sampling with cached Apple Silicon GPU utilization and CPU-priority sensor selection (`CPU Core Average` → `CPU` category), removed duplicate sparkline pushes during UI renders, and added a monotonic `renderSeq` guard in `app.js` to drop stale out-of-order async UI updates.
- **Full EN/TR Localization, Accessibility & Keyboard UX:** Completed English/Turkish parity across all 6 tabs, all 5 modals (syncing `document.documentElement.lang` dynamically), memory pressure labels, ARIA labels, and empty LaunchAgent program names; added macOS keyboard shortcuts (`⌘1`–`⌘6`, `⌘R`, `⌘,`, `⌘W`, `Esc`) with editable/modal guards and focus restoration, `@media (prefers-reduced-motion: reduce)`, and unclipped `:focus-visible` focus rings.

### Changed
- **CI, Release & Packaging Hygiene:** Pointed Dependabot Cargo monitoring to the workspace root (`/`), upgraded `build-exis.sh` to enforce all 4 version manifests plus `EXIS_RELEASE_TAG` / `GITHUB_REF_NAME` tag matching, switched CI and Release default macOS runners to `macos-latest` (`arm64`) while removing retired `macos-14` (keeping `macos-26` and `macos-15` dispatch fallbacks), added PR-only concurrency cancellation and `PRIVACY.md` / `TERMS.md` bundle & DMG assertions in CI, and added `~/Library/Application Support/EXIS` to `packaging/homebrew/exis.rb` `zap trash:`.
- Expanded automated workspace test suite to **112 unit tests** across all crates (`exis`, `exis-fan-helper`, `exis-core`, `exis-macos`, `exis-providers`, `exis-bench`, `exis-ui`).

## [2.6.0] - 2026-12-27

### Added
- **Modular Cargo Workspace (`93.1% Rust`):** Re-architected EXIS into five reusable Rust crates (`exis-core`, `exis-macos`, `exis-providers`, `exis-bench`, `exis-ui`) paired with a thin Tauri v2 macOS shell.
- **Native macOS System Settings Sidebar UI:** Replaced the horizontal top bar with a 204 px sidebar across 6 zero-root sections (`Overview`, `Models`, `Cleanup`, `AI Tuning`, `System`, `Diagnostics`), 3-card hero KPI strip, pure-Rust inline SVG 60-second sparklines (RAM % and CPU °C), downward-opening accordions for extra tools, and fluent Turkish & English localization.
- **Single-Source Memory & Metal GPU Telemetry (`Metric<T>`):** Reads Mach `host_statistics64` directly with Apple Activity Monitor's formula `(Anonymous − Purgeable + Wired + Compressor) × page_size` and Metal `MTLDevice.recommendedMaxWorkingSetSize`, removing fake `0` fallbacks (`Value | Unavailable | Unsupported`).
- **MacBook Battery Health:** Reads `AppleSmartBattery` cycle count, maximum capacity %, charge state, and adapter wattage via `Metric<T>` (cleanly omitted as `Unsupported` on desktop Mac mini / Studio).
- **Universal Local AI Model Inventory & Interactive GGUF / MLX Calculator:** Unifies Ollama, LM Studio, MLX / Hugging Face Hub (`snapshots/` symlinks vs. `blobs/`), llama.cpp / Jan / GPT4All / KoboldCpp (GGUF/safetensors header-verified), and loopback OpenAI endpoints, with File Path Inspector (`Symlink → Target`), Fit Diagnosis (`Comfortable / Tight / Does Not Fit`), `4K–32K` GGUF Q4 vs. Apple MLX 4-bit calculator, and `PathGuard` + shared-blob `ref_count` safe/clean deletion.
- **Zero-Root Cleanup Suite (`Cleanup`):** Scans allowlisted developer/AI caches (Xcode DerivedData, DeviceSupport/Simulators, Homebrew, Cargo, npm/pnpm/Yarn, pip/uv, temporary AI transfer caches, Chrome/VS Code/Cursor), 500 MB+ Large Files (`~/Downloads`, `~/Desktop`), Application Leftovers (`/Applications/*.app` → `~/Library`), and the single-source `ExisPaths` **Zero-Leftover EXIS Uninstaller** — strictly `PathGuard`-validated and macOS Trash-only.
- **AI Tuning, Live Prompt Lab & Centralized Atomic Rollback:** Five speed/low-token presets, advanced Ollama settings & service controls, `exis-bench` live custom prompt + response preview + Before/After `tok/s`, TTFT, GPU %, and swap comparison, backed by `TransactionEngine` (`0700` SHA-256 backups, atomic `rename`, health-check rollback, active rollback stack in `journal.jsonl`).
- **User Startup Manager (`~/Library/LaunchAgents`):** Safe, reversible enable/disable control strictly for user-owned LaunchAgents (rejecting symlinks and `com.apple.*`), recorded in `TransactionEngine`.
- **30-Second Read-Only Onboarding:** Zero-root Hardware Mirror displaying real RAM, Metal GPU budget, recommended model size class, and primary finding on first launch.

### Changed
- Capped Apple Silicon CPU sensor labels to exact physical core counts (`sysctl hw.perflevel0/1.physicalcpu`) plus `CPU Die Peak` and localized sensor display names in Turkish.
- Supported desktop `Ollama.app` profile tuning via SHA-256 tracked `ollama-env.json` + `/bin/launchctl setenv` when no Ollama `LaunchAgent` plist is installed.
- Expanded automated workspace test suite to **99 unit tests** across all crates (`exis`, `exis-fan-helper`, `exis-core`, `exis-macos`, `exis-providers`, `exis-bench`, `exis-ui`).

### Security
- **Permanently disabled legacy `setuid` (`4750` / `4755`) fan helper installation and all manual `set`/`watch` AppleSMC write paths** fail-closed across UI, Tauri IPC, Rust backend, helper CLI, and bundler (superseding the opt-in `4750` path from v2.5.1). Retained passive detection and explicitly confirmed **Restore Automatic** / **Remove Legacy Helper** recovery for pre-existing installations; documented permanent Developer ID `SMAppService` + XPC design in `docs/SECURITY_DAEMON_RFC.md`.
- Hardened `build-exis.sh` to strip any non-main workspace executables from `EXIS.app/Contents/MacOS/` before inside-out signing and verify fail-closed that only `exis` is bundled alongside sealed `LICENSE`, `THIRD_PARTY_LICENSES.md`, `PRIVACY.md`, and `TERMS.md`.
- Marked all internal workspace crates `publish = false` and configured `deny.toml` (`allow-wildcard-paths = true`) so `cargo-deny` passes strictly while denying registry wildcards.

### Removed
- Removed the dedicated `Fan` tab, tray fan entries, and menu bar fan RPM toggle in favor of the zero-root `Cleanup` suite and folded hardware temperature accordions under `Overview`.

## [2.5.1] - 2026-12-23

### Hardened Local Fan Control (Opt-In)
- **Re-enabled working fan speed control (`exis-fan-helper`)** without requiring a paid Apple Developer ID certificate, while tightening local installation safeguards:
  - Explicit unchecked hardware risk acknowledgment checkbox (`TERMS.md`) required before admin elevation.
  - Strict pre-install `codesign --verify --strict` + non-symlink validation on the bundled helper binary.
  - Tightened helper permissions from world-executable `4755` to **`root:staff` `4750`** (removing world read/execute).
  - Strict runtime argument allowlist (`auto-all`, `auto <0..3>`, `set <0..3> <800..=10000>`), crash-safe parent-PID/heartbeat watchdog, Soft Thermal Guard, 100°C emergency lock, and automatic return to macOS Automatic on quit or uninstall.
  - Added cached `is_fan_helper_outdated()` startup banner prompting one-click update or removal when an older or legacy `4755` helper is detected.
  - *(Apple Developer ID signed `SMAppService` LaunchDaemon + XPC with Team ID verification remains the planned future upgrade.)*

### Ollama Safety & Legal Bundling
- **Ollama LaunchAgent plist backup & Restore:** Automatically saves a pristine `0600` `.exis-backup` copy before modifying the user's Ollama `LaunchAgent` plist, validates backup integrity with `plutil -lint`, and adds a **"Restore / Geri Al"** button in the AI Settings tab (`restore_ollama_plist_backup`).
- **License notices inside bundle & DMG:** `build-exis.sh` now copies `LICENSE` and `THIRD_PARTY_LICENSES.md` into `EXIS.app/Contents/Resources/` **before** inside-out code signing (so they are sealed by the signature) and into the distributed `.dmg` root.

## [2.5.0] - 2026-12-23

### Security & macOS Release Hardening (P0)
- **Disabled legacy `setuid root` (`4755`) fan helper installation** fail-closed in `commands.rs` and UI until an Apple Developer ID signed `SMAppService` LaunchDaemon + XPC service with Team ID verification ships; preserved the safe fan-restore and uninstall path for existing legacy installations, and stopped bundling `exis-fan-helper` inside `EXIS.app`.
- **Rebuilt macOS signing & notarization pipeline (`build-exis.sh`, `ci.yml`, `release.yml`)**: removed deprecated `--deep` signing in favor of inside-out signing, added Apple Developer ID Application + Hardened Runtime (`--options runtime --timestamp`) + `notarytool` notarization + `stapler` stapling via environment variables / GitHub Secrets (zero credentials in repo).
- **Tray Clean Memory confirmation:** Right-click tray "Clean Memory" now opens the confirmation dialog instead of silently quitting applications; all app and model checkboxes default to **unchecked**.

### Correctness, Entitlements & Documentation (P1)
- Added `Info.plist` (`NSAppleEventsUsageDescription`), `Entitlements.plist` (`com.apple.security.automation.apple-events`), and `LSMinimumSystemVersion = 13.0` (`hardenedRuntime: true`).
- Verified apps actually terminated in `clean_memory_impl` (checking `osascript` exit status and polling the process table) before reporting them in `closed_apps`.
- Switched `is_system_process()` to exact process-name matching (no longer hiding `Docker`, `Docker Desktop`, or `Birdfont`) and grouped Electron/macOS apps by `CFBundleIdentifier` instead of assuming any `"Electron"` process is VS Code.
- Eliminated redundant 1 Hz `apply_fan_auto_all()` root invocations in steady-state Automatic mode while preserving fail-closed restoration on startup, transitions, sensor faults, and exit.
- Fixed `README.md` Homebrew quarantine wording and added zero-root `scripts/verify-telemetry.sh` referenced by `COMPATIBILITY.md`.

### Privacy, Licensing, Accessibility & Quality (P2)
- Added KVKK-compliant `PRIVACY.md` (TR/EN), `TERMS.md` (with explicit hardware/fan risk disclosure), and `THIRD_PARTY_LICENSES.md` covering all 227 macOS `arm64` crates including the 5 MPL-2.0 crates; added `license = "MIT"` to `Cargo.toml` and enabled `cargo-deny check licenses` in CI.
- Added macOS system locale auto-detection on first launch, dynamic app version display (`get_app_version`, fixing hardcoded `EXIS v2.0` report header), missing `bannerSensorFault`/`bannerHelperError` i18n strings, clean zero-sudo `scripts/uninstall-exis.sh`, signed updater policy, full ARIA/keyboard/reduced-motion accessibility, and clean HTML5 markup.

## [2.4.4] - 2026-12-23

### Performance & Apple Silicon Responsiveness
- Eliminated the ~5.2s macOS IORegistry GPU tree walk triggered on every snapshot by disabling unused `sysinfo` default features (`gpu`, `component`, `network`, `user`) and switching `collect_snapshot()` to targeted memory/CPU/process refresh (`~5,299 ms` → `~4.3 ms` warm, `>1,200×` faster).
- Released the `SNAPSHOT_SYS` mutex immediately after reading process/memory telemetry (~3 ms), eliminating multi-second queuing under concurrent snapshot callers (`10.9 s` → `10.6 ms`).
- Replaced repeated `/usr/sbin/sysctl` process spawns with native macOS `sysctlbyname` FFI and cached static/slow-changing telemetry (`iogpu.wired_limit_mb`, root disk space, installed Ollama models, and login-item status) with explicit cache invalidation on manual refresh (`⌘R` / Refresh / Scan).
- Optimized `mac_hw::read_temp_sensors()` (`99.8 ms` → `19.7 ms`): cached SMC key metadata to halve Mach IPC calls, filtered out unused `T*` keys, made `IOHIDEventSystem` fallback conditional/cached, and shared the 1s thermal thread's fresh hardware readings with tray and UI snapshot callers to eliminate 3× SMC/IOKit contention.
- Moved `safety_override`, `ai_boost_active`, and `thermal_phase` reads to lock-free atomics, parallelized tray AI service probes, skipped redundant `tray.set_title()` updates, and moved tray Quit fan restoration off the AppKit main thread.
- Scoped frontend `renderSnapshot()` DOM updates to the active tab, patched the 34-row sensor table and RAM SVG chart in place, and replaced the global `document.body` `MutationObserver` + `data-dyn-style` with static CSP-safe CSS classes (`WKWebView` render+layout `2.20 ms` → `0.68 ms`).

## [2.4.3] - 2026-12-23

### UI Responsiveness
- Offloaded blocking Tauri commands to async `spawn_blocking`, parallelized local AI port probes, paused UI polling while hidden, and cached static `sw_vers`/`hw.model`/UID lookups (#18).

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

[2.6.1]: https://github.com/mduhanfindikci/exis/compare/v2.6.0...v2.6.1
[2.6.0]: https://github.com/mduhanfindikci/exis/compare/v2.5.1...v2.6.0
[2.5.1]: https://github.com/mduhanfindikci/exis/compare/v2.5.0...v2.5.1
[2.5.0]: https://github.com/mduhanfindikci/exis/compare/v2.4.4...v2.5.0
[2.4.4]: https://github.com/mduhanfindikci/exis/compare/v2.4.3...v2.4.4
[2.4.3]: https://github.com/mduhanfindikci/exis/compare/v2.4.2...v2.4.3
[2.4.2]: https://github.com/mduhanfindikci/exis/compare/v2.4.1...v2.4.2
[2.4.1]: https://github.com/mduhanfindikci/exis/compare/v2.4.0...v2.4.1
[2.4.0]: https://github.com/mduhanfindikci/exis/compare/v2.3.0...v2.4.0
[2.3.0]: https://github.com/mduhanfindikci/exis/compare/v2.2.0...v2.3.0
[2.2.0]: https://github.com/mduhanfindikci/exis/compare/v2.1.0...v2.2.0
[2.1.0]: https://github.com/mduhanfindikci/exis/compare/v2.0.1...v2.1.0
[2.0.1]: https://github.com/mduhanfindikci/exis/compare/v2.0.0...v2.0.1
[2.0.0]: https://github.com/mduhanfindikci/exis/releases/tag/v2.0.0
