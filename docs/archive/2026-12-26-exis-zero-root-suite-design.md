# EXIS — Zero-Root Apple Silicon Flagship Suite Design Spec

- **Date:** 2026-12-26
- **Status:** Implemented in `v2.6.0` — Archived (see [`docs/SPEC.md`](../SPEC.md) for current architecture)
- **Scope:** Full replacement of the removed `Fan` tab with a unified, **100% zero-root** Apple Silicon Local AI, Storage Cleanup, App Leftover Uninstaller, Startup Manager, Live Telemetry Graphs, Battery Health, and Prompt/Benchmark Lab suite.

---

## 1. Intent & Why

EXIS previously devoted an entire top-level tab (`Fan`) to fan control that cannot write hardware RPMs without root privileges and Apple Developer ID signing (`SMAppService` + XPC). Keeping a read-only fan tab made the application feel incomplete.

Meanwhile, the highest-starred open-source macOS utilities (`tw93/Mole` 70k+ stars, `exelban/stats` 30k+ stars, `alienator88/Pearcleaner` 15k+ stars, `mactop`/`macmon` 2.4k+ stars) and top-grossing Mac App Store tools (CleanMyMac, DaisyDisk, iStat Menus) prove that Apple Silicon users face **four universal, 100% root-free daily pain points**:

1. **Hidden SSD Starvation ("System Data 120 GB"):** Xcode DerivedData, Simulators, Homebrew, Cargo, npm/pnpm, pip/uv, browser caches, large forgotten downloads, and orphaned app leftovers silently fill 256 GB / 512 GB Macs.
2. **Local AI Memory & Disk Blindness:** Models scattered across Ollama, LM Studio, MLX/Hugging Face, and GGUF directories; KV-cache swap spirals; no simple way to test prompt throughput before vs. after tuning.
3. **Background Bloat at Login:** Invisible user `~/Library/LaunchAgents` consuming unified memory needed by IDEs and local LLMs.
4. **Fragmented Hardware Health:** No unified zero-root desktop view combining Activity Monitor-exact RAM, Metal GPU budget, 60-second live trend graphs, real physical core temperatures, and MacBook battery health.

---

## 2. Goals, Non-Goals & Anti-Goals

### Goals
- **Completely remove the `Fan` tab** and all fan-control UI controls, tray fan entries, and `bar_show_fan` toggles (keep `docs/SECURITY_DAEMON_RFC.md` archived for future reference; keep passive detection/removal ONLY if a legacy `4750` file already exists on disk).
- **Preserve the crisp 6-tab Apple HIG ceiling** — never bloat navigation beyond 6 focused tabs:
  1. `Kokpit` (`Cockpit`)
  2. `Modeller` (`Models`)
  3. `Depolama` (`Storage`)
  4. `AI Ayarları` (`AI Studio`)
  5. `Sistem` (`System & Prefs`)
  6. `Debug` (`Diagnostics`)
- **100% Zero-Root, 100% Offline, 100% Reversible:**
  - Every file cleanup action goes through `PathGuard` (allowlisted roots under `$HOME`, `canonicalize()`, symlink rejection, zero blind `rm -rf`) and defaults to **macOS Trash** (`NSFileManager.trashItemAtURL`).
  - Every LaunchAgent disable/enable action uses SIP-protected `/bin/launchctl` + `TransactionEngine` SHA-256 backup.
  - Zero external network calls (strictly `127.0.0.1` / `localhost` / `[::1]`).
  - Zero fake `0` fallbacks (`Metric<T>`: desktop Mac mini reports Battery as `Unsupported` and cleanly omits it).
- Maintain **90–95% Rust** codebase ratio, zero `.unwrap()`/`.expect()` in production Rust, strict zero-`unsafe-inline`/`unsafe-eval` CSP, natural TR & EN localization, and `./scripts/verify.sh` passing after every phase.

### Non-Goals & Anti-Goals
- No physical fan RPM writes or `setuid` helpers (`AGENTS.md` Section 4 remains strictly enforced).
- No blind system-wide `/Library` or `/System` deletion; never delete user documents, source code repos, or AI model weights from the Storage cleaner (model weight deletion stays exclusively in `Modeller` with `ref_count` protection).
- No Electron/JS bloat, no neon AI dashboard clichés, no cramped card walls, no dead buttons.

---

## 3. Approaches Considered & Selected Choice

- **Approach A (Storage & Developer/AI Cleaner only):** Replaces `Fan` with `Depolama` (Dev/AI caches, Large Files, App Leftover Uninstaller). High viral utility, focused scope.
- **Approach B (Pure Apple Silicon AI Lab only):** Replaces `Fan` with live GPU/power graphs + Prompt Lab + GGUF/MLX comparator. Deep for LLM developers, narrow audience.
- **Approach C (System Maintenance Suite):** Adds LaunchAgents manager, Battery health, and Live telemetry trends alongside Storage.
- **Selected by User — Unified Phased Suite (A + B + C):** Combines all three into the clean 6-tab architecture in **3 clean, verified implementation phases** so every module ships tested, uncluttered, and reversible.

---

## 4. Detailed Architecture & Module Design

### New Rust Core / Platform Modules
1. **`crates/exis-core/src/storage.rs` (Pure Rust, unit-tested):**
   - Typed `CacheCategory` definitions (Xcode DerivedData, iOS DeviceSupport, Homebrew, Cargo Registry Cache, npm/pnpm/yarn, pip/uv, AI temp caches, Safe User Caches) with safety explanations (TR/EN) and allowlist path specifications.
   - `LargeFileEntry`, `AppLeftoverPlan`, `CleanupPlan`, `CleanupResult` structs.
   - `BatteryHealth` & `TelemetryRingBuffer` (60-sample fixed ring buffer + pure-Rust SVG polyline path generator for crisp CSP-strict sparklines!).
   - Interactive `KvScenarioComparison` (compares GGUF Q4 vs. MLX 4-bit across 4K/8K/16K/32K contexts and `f16`/`q8_0`/`q4_0`).
2. **`crates/exis-macos/src/storage.rs`:**
   - Read-only fast scanner for allowlisted developer/AI caches and 500 MB+ files in `~/Downloads` & `~/Desktop` (bounded depth, never follows symlinks).
   - **App Leftover Scanner (*Pearcleaner*-style):** Scans `/Applications/*.app`, reads `Info.plist` (`CFBundleIdentifier`, `CFBundleName`), and finds exact matching leftovers under `~/Library/{Application Support,Caches,Preferences,Logs,Containers,Saved Application State}` (strictly excluding `com.apple.*` and EXIS itself!).
   - Trash-only safe cleanup executor (`move_to_trash` gated by `PathGuard` + explicit `confirmed: bool`).
3. **`crates/exis-macos/src/battery.rs`:**
   - Reads macOS `AppleSmartBattery` via IOKit (`IORegistryEntryCreateCFProperties` or `/usr/sbin/ioreg -rn AppleSmartBattery`) returning `Metric<BatteryHealth>` (`cycle_count`, `max_capacity_pct`, `current_charge_pct`, `is_charging`, `adapter_watts`). Returns `Metric::Unsupported` cleanly on Mac mini / Mac Studio / Mac Pro!
4. **`crates/exis-macos/src/launch_agents.rs`:**
   - Read-only scanner for user `~/Library/LaunchAgents/*.plist` (label, program path, run-at-load, disabled status via `/bin/launchctl print-disabled gui/<uid>`).
   - Safe reversible **Disable / Enable** toggle via `/bin/launchctl disable` / `enable` + `bootout` / `bootstrap`, recording every toggle in `TransactionEngine` (`journal.jsonl`)!
5. **`crates/exis-bench/src/lib.rs` (Prompt Lab extension):**
   - Extend `BenchmarkResult` with `response_preview: String` (trimmed model reply) so users can enter any custom test prompt in `AI Ayarları`, see the real model output alongside `tok/s`, `TTFT`, `GPU offload %`, `swap delta`, and `thermal delta`!

### Tab-by-Tab User Experience (6 Clean Tabs)
1. **`Kokpit` (`Cockpit`):**
   - Top row: **Bellek (RAM)** (with 60s inline SVG sparkline) · **Çalışan AI Modelleri** (clean bottom action bar).
   - Middle row: **Donanım & Termal** (CPU/GPU temp, thermal state, GPU % sparkline, + MacBook Battery Health row only when `Metric::Value`) · **Disk & Tahmini Tasarruf** (SSD free + 1-click jump to `Depolama`).
   - Bottom row: **En Çok RAM Kullanan Uygulamalar** · **Kategorili Akordiyon Sıcaklık Sensörleri** (`CPU` exact physical cores, `GPU`, `Sistem`, `SSD`).
2. **`Modeller` (`Models`):**
   - Unified multi-provider inventory + Path Inspector + Safe/Clean Delete + **Interactive KV & Context / GGUF vs. MLX Calculator**.
3. **`Depolama` (`Storage` — replaces `Fan`):**
   - **Geliştirici & AI Önbellekleri** (category cards with GB size, Finder, Trash with confirmation)
   - **Büyük Dosyalar (500 MB+)** (`~/Downloads`, `~/Desktop` → Finder / Trash)
   - **Uygulama Artık Kaldırıcı** (pick `.app` → transparent `~/Library/...` leftover list → Move to Trash)
4. **`AI Ayarları` (`AI Studio`):**
   - 5 Speed/Low-Token Profiles + Interactive Scientific Manual Tuning + Ollama Service Control
   - **Canlı Hız Testi & Prompt Laboratuvarı** (model selector + custom prompt input + Önce/Sonra benchmark table + live generated response preview)
   - Active Un-Reverted Rollback Stack (`journal.jsonl`) + Archive Prune.
5. **`Sistem` (`System & Prefs`):**
   - **Başlangıç Öğeleri (`LaunchAgents`)** (enable/disable with confirmation & undo)
   - **Genel Ayarlar & Menü Çubuğu** (TR/EN, Light/Dark, Launch at login, Dock icon, RAM/Temp/AI menu bar toggles — zero fan options)
   - **EXIS'i Tamamen Kaldır (Sıfır Artık)** + passive legacy `4750` helper cleanup alert ONLY if present on disk.
6. **`Debug` (`Diagnostics`):**
   - Local AI Port & Latency Scanner (`127.0.0.1`)
   - Listening Localhost Ports Summary (read-only)
   - Diagnostic Report + Copy + Open Activity Monitor.

---

## 5. Phased Implementation Plan (3 Clean Atomic Waves)

- **Wave 1 — Remove `Fan` Tab & Ship `Depolama` (`Storage & Cleanup`):**
  - Remove `Fan` tab/tray/prefs references cleanly; move categorized temperature accordions to `Kokpit`.
  - Implement `exis-core::storage` + `exis-macos::storage` (Dev/AI Cache Scanner, Large File Finder, App Leftover Scanner, Trash-only `PathGuard` cleanup) + `Depolama` tab UI + full unit tests + `./scripts/verify.sh`.
- **Wave 2 — Startup Manager (`LaunchAgents`), MacBook Battery Health & Live 60s SVG Sparklines:**
  - Implement `exis-macos::launch_agents` + `exis-macos::battery` + `exis-core` 60-sample ring buffer & pure-Rust SVG sparklines.
  - Wire into `Kokpit` and `Sistem` tabs + full unit tests + `./scripts/verify.sh`.
- **Wave 3 — AI Prompt Lab + Interactive KV / GGUF vs. MLX Calculator + Final Polish & Docs:**
  - Extend `exis-bench` with custom prompt + `response_preview`; add interactive KV/Context/MLX calculator in `Modeller`.
  - Update `README.md`, `README.tr.md`, `docs/SPEC.md`, `docs/WIREFRAMES.md`, and run complete `./scripts/verify.sh`, CSP audit, and live macOS app verification.
