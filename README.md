# EXIS

**Zero-root local AI, unified memory, and safe cleanup cockpit for Apple Silicon Macs — 100% offline.**

[![Latest Release](https://img.shields.io/github/v/release/mduhanfindikci/exis?label=Release)](https://github.com/mduhanfindikci/exis/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Platform: Apple Silicon](https://img.shields.io/badge/Platform-macOS%2013.0%2B%20Apple%20Silicon%20only-black.svg)](docs/COMPATIBILITY.md)
[![Privacy: 100% Offline](https://img.shields.io/badge/Privacy-100%25%20Offline%20(localhost)-green.svg)](PRIVACY.md)

**[Türkçe dokümantasyon → `README.tr.md`](README.tr.md)** · **[Documentation Index → `docs/README.md`](docs/README.md)** · **[Changelog → `CHANGELOG.md`](CHANGELOG.md)**

---

## Why EXIS?

Running local LLMs and developer tools on Apple Silicon Macs creates three everyday headaches that standard macOS utilities do not solve together:

1. **Real Unified Memory & Metal GPU Visibility:** macOS reports memory differently across tools. EXIS reads Mach `host_statistics64` with Apple Activity Monitor's exact formula alongside Metal `recommendedMaxWorkingSetSize`, so you know in 3 seconds how much memory is actually free before loading a model.
2. **Unified Local AI Model Map & Memory Fit:** Models pile up across Ollama, LM Studio, Hugging Face/MLX, and local GGUF folders. EXIS lists them in one place, shows exact file paths (`Symlink → Target`), diagnoses whether a model fits comfortably or will spill into SSD swap, and protects shared model blobs (`ref_count > 1`) when deleting.
3. **Safe Zero-Root Cleanup & Reversibility:** Reclaim gigabytes of Xcode, Homebrew, Cargo, npm/pnpm, pip/uv, browser/editor caches, 500 MB+ files, and application leftovers strictly via macOS Trash (`PathGuard`-validated, zero `sudo`, zero blind `rm -rf`) — and undo any EXIS Ollama or startup setting change in one click.

---

## Install (v2.6.1)

> **System Requirements:** **macOS 13.0 (Ventura) or later** on **Apple Silicon (`arm64` — M1, M2, M3, M4, M5+)**.
>
> **Intel (`x86_64`) Macs are not supported.**

### Option 1 — Homebrew Cask (Recommended)

```bash
brew tap mduhanfindikci/tap
brew install --cask exis
```

To upgrade an existing installation:

```bash
brew update && brew upgrade --cask exis
```

### Option 2 — Direct Download (GitHub Releases)

Download the latest Apple Silicon disk image directly from **[GitHub Releases (`v2.6.1`)](https://github.com/mduhanfindikci/exis/releases/latest)** (`EXIS-v2.6.1-AppleSilicon.dmg`) and drag **EXIS.app** to **Applications**.

Verify download integrity and SLSA Build Provenance:

```bash
shasum -a 256 -c SHA256SUMS.txt
gh attestation verify EXIS-v2.6.1-AppleSilicon.dmg --repo mduhanfindikci/exis
```

> **Signing & Gatekeeper Note:** Public builds are currently ad-hoc signed (not yet Apple Developer ID notarized). If macOS Gatekeeper prompts on first launch, clear quarantine after verifying the SHA-256 checksum above:
> ```bash
> xattr -dr com.apple.quarantine /Applications/EXIS.app
> ```

### Option 3 — Build from Source

Prerequisites: Apple Silicon Mac (macOS 13.0+), Rust (`rustup`), Xcode Command Line Tools, and Tauri CLI v2 (`cargo install tauri-cli --version "^2" --locked`).

```bash
git clone https://github.com/mduhanfindikci/exis.git
cd exis
./scripts/verify.sh   # Version consistency + rustfmt + clippy (-D warnings) + 112 workspace tests
./build-exis.sh       # Builds EXIS.app and DMG locally into dist/
```

---

## Screenshots & Demo

Real Apple Silicon screenshots and walkthrough media live in [`assets/screenshots/`](assets/screenshots/README.md).

*(Media captures for v2.6.1 are tracked in [`assets/screenshots/README.md`](assets/screenshots/README.md) and will be embedded directly here once uploaded.)*

---

## What Ships Today (v2.6.1)

EXIS uses a native **macOS System Settings sidebar** layout organized into 6 zero-root sections, available in **English** and **Turkish** with Light & Dark modes, keyboard shortcuts (`⌘1`–`⌘6`, `⌘,`, `⌘R`, `⌘W`), and ARIA semantics:

| Section | Active Capabilities in v2.6.1 |
| :--- | :--- |
| **Overview** (`Genel Bakış`) | 3-card hero strip (**Memory**, **Thermal**, **Storage**) with pure-Rust inline SVG 60-second sparklines, Mach `host_statistics64` RAM + Metal GPU working set, automatic MacBook Battery Health (`AppleSmartBattery`, cleanly omitted on desktop Macs), active local AI engines, selective RAM cleaner, top memory apps, and downward-opening temperature sensor accordions (`CPU`, `GPU`, `System`, `SSD`). |
| **Models** (`Modeller`) | Unified local inventory for **Ollama**, **LM Studio**, **MLX / Hugging Face Hub**, **llama.cpp / Jan / GPT4All / KoboldCpp** (verified via GGUF/safetensors headers), and loopback OpenAI endpoints. Downward accordions for **File Locations** (`Symlink → Target`, Reveal in Finder, Copy Path) and **Memory Fit & Context Calculator** (**Comfortable / Tight / Does Not Fit** + **GGUF Q4 vs. Apple MLX 4-bit** matrix across `4K–32K`). Safe Delete (Ollama API / macOS Trash) & double-confirmed Clean Delete (`PathGuard` + `ref_count`). |
| **Cleanup** (`Temizlik`) | Allowlisted developer & AI cache scanner (Xcode DerivedData, DeviceSupport/Simulators, Homebrew, Cargo, npm/pnpm/Yarn, pip/uv, temporary Hugging Face transfer caches, Chrome/VS Code/Cursor), **Large Files (500 MB+)** (`~/Downloads`, `~/Desktop`), **Application Leftovers** (`/Applications/*.app` → `~/Library`), and the **Completely Uninstall EXIS** zero-leftover tool (`ExisPaths`). Every cleanup is `PathGuard`-validated and moves strictly to **macOS Trash**. |
| **AI Tuning** (`Yapay Zeka`) | Five speed & memory profiles (*Ultra Fast*, *Low Token / Economic*, *Balanced*, *Code & Deep Analysis*, *Quiet & Cool*), downward accordions for **Advanced Ollama Settings & Service Control** (`Flash Attention`, `KV Cache f16/q8_0/q4_0`, `Keep-Alive`, `Max Loaded Models`, `Num Parallel`), and **Live Prompt & Speed Benchmark (`exis-bench`)** measuring Before → After `tok/s`, TTFT, GPU offload %, swap delta, and live reply preview. |
| **System** (`Sistem`) | General & Menu Bar preferences (RAM %, CPU °C, AI status; EN/TR; System/Light/Dark), centralized **Backups & Rollback** (`journal.jsonl`, `0700` SHA-256 backups, atomic `rename`, health-check rollback), and a reversible user-only **Startup Items (`~/Library/LaunchAgents`)** manager. |
| **Diagnostics** (`Tanı`) | Loopback (`127.0.0.1`) AI port & latency scanner, Activity Monitor shortcut, and copyable technical diagnostic report. |

---

## Security & Privacy Guarantees

- **100% Offline by Default:** Every HTTP probe is restricted in code to loopback (`127.0.0.1`, `localhost`, `[::1]`). Zero analytics, zero crash uploads, zero external telemetry. See [`PRIVACY.md`](PRIVACY.md).
- **Zero-Root Architecture:** EXIS requires no `sudo` and ships no `setuid` helpers (`EXIS.app` bundles strictly the main `exis` executable). Legacy setuid fan helper installation and all manual fan write paths remain disabled fail-closed across every layer; if a pre-v2.5 helper exists on disk, EXIS offers passive detection and confirmed safe removal only. See [`SECURITY.md`](SECURITY.md) and [`docs/SECURITY_DAEMON_RFC.md`](docs/SECURITY_DAEMON_RFC.md).
- **Strict CSP & Zero Production Panics:** Zero `unsafe-inline` / `unsafe-eval` / wildcards in `tauri.conf.json`, zero inline `on*=` or `style=` attributes, zero `.unwrap()` / `.expect()` in production Rust, SIP-protected absolute binary paths only, and automated `cargo-deny`, `cargo-audit`, and CodeQL checks on every PR.

---

## Architecture

EXIS is a modular Cargo workspace (**92.4% Rust** — `19,674` of `21,299` lines across `crates/`, `app/src-tauri/src/`, and `app/frontend/`):

```text
exis/
├─ Cargo.toml                     # Workspace root (single source of version)
├─ crates/
│  ├─ exis-core/                  # Pure Rust: Metric<T>, RAM formula, KV/MLX fit, optimizer, PathGuard, ref_count, TransactionEngine
│  ├─ exis-macos/                 # macOS FFI: host_statistics64, Metal working set, SMC/IOKit, Battery, Storage, LaunchAgents, Trash, ExisPaths
│  ├─ exis-providers/             # ModelProvider trait: Ollama, LM Studio, MLX/HF, GGUF header validator, loopback OpenAI
│  ├─ exis-bench/                 # Reproducible tok/s, TTFT, GPU offload %, swap & response-preview benchmark engine
│  └─ exis-ui/                    # Pure-Rust Apple HIG sidebar view renderer (EN/TR, 30s onboarding, SVG sparklines, ARIA)
├─ app/
│  ├─ src-tauri/                  # Thin Tauri v2 shell, menu bar tray, strict CSP, async IPC
│  └─ frontend/                   # Apple HIG CSS tokens + thin CSP-strict DOM event bridge
├─ docs/                          # Specifications, compatibility matrix, design system, RFCs & archive
├─ packaging/homebrew/            # Homebrew Cask template
└─ scripts/                       # verify.sh, release-check.sh, uninstall-exis.sh, verify-telemetry.sh
```

---

## Documentation

Browse the full documentation hub in **[`docs/README.md`](docs/README.md)**, including:
- [`docs/COMPATIBILITY.md`](docs/COMPATIBILITY.md) — Hardware-verified vs. unit-tested Apple Silicon matrix & Activity Monitor comparison protocol
- [`docs/SPEC.md`](docs/SPEC.md) — Current v2.6.1 architecture, implemented contracts, and future RFC boundary
- [`docs/DESIGN_SYSTEM.md`](docs/DESIGN_SYSTEM.md) — Apple HIG tokens, 8 px grid, accessibility & anti-slop rules
- [`docs/UNINSTALL.md`](docs/UNINSTALL.md) — Complete `ExisPaths` registry and zero-leftover removal guide
- [`PRIVACY.md`](PRIVACY.md) · [`TERMS.md`](TERMS.md) · [`SECURITY.md`](SECURITY.md) · [`CONTRIBUTING.md`](CONTRIBUTING.md)

## License

MIT License — see [`LICENSE`](LICENSE) and [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md).
