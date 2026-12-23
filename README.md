# EXIS

[![CI](https://github.com/mduhanfindikci/exis/actions/workflows/ci.yml/badge.svg)](https://github.com/mduhanfindikci/exis/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/mduhanfindikci/exis?color=0a84ff)](https://github.com/mduhanfindikci/exis/releases/latest)
[![Platform](https://img.shields.io/badge/macOS-Apple%20Silicon-black?logo=apple)](https://github.com/mduhanfindikci/exis/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

**Unified Memory, Thermal & Local AI Control Center for Apple Silicon Macs.**

EXIS is a lightweight, native macOS menu bar application built with **Rust**, **Tauri v2**, and direct **AppleSMC / IOKit** hardware telemetry.

## Key Features

- **Unified Memory & Pressure Cockpit:** Live RAM usage, swap tracking, Apple Silicon wired GPU memory ceiling, and selective graceful background app cleanup.
- **Native Hardware Sensors (AppleSMC + IOKit):** Reads CPU cores, GPU clusters, memory proximity, power manager die, and NVMe SSD temperatures directly with zero external binaries.
- **Zero-Root Monitoring & Optional Hardened Fan Control:**
  - Works out of the box in **zero-root Read-Only mode** on all Apple Silicon Macs (including fanless MacBook Air models) for live CPU, GPU, memory, power manager, NVMe SSD, and fan RPM telemetry.
  - **Optional Fan Speed Control (`exis-fan-helper`):** Requires explicit user risk acknowledgment (`TERMS.md`) and one-time macOS administrator authorization to install a minimal, zero-network helper at `/Library/Application Support/EXIS/exis-fan-helper` (`root:staff`, `4750` — no world execute), verified with `codesign --verify --strict` prior to elevation. Enforces strict SMC key allowlisting, hardware min/max RPM clamping, Soft Thermal Guard, 100°C emergency lock, crash-safe watchdog restoration, and automatic return to macOS Automatic on quit or uninstall. *(Planned upgrade once an Apple Developer ID is provisioned: blessed `SMAppService` LaunchDaemon + XPC with Team ID caller verification.)*
- **Local AI Awareness & Ollama Tuning:** Detects **Ollama**, **LM Studio**, **llama.cpp**, **Apple MLX**, **Jan**, and **ComfyUI** on `127.0.0.1`, with KV-cache-aware model fit calculation and `LaunchAgent` plist sync.
- **Native macOS Experience:** Monochrome Retina template menu bar icon, Light/Dark Graphite theme, full **English & Turkish** localization (auto-detects macOS system language on first launch), keyboard-accessible controls, and macOS shortcuts (`⌘1–6`, `⌘R`, `⌘,`, `⌘W`).

## Installation

### Option 1: Homebrew Cask

```bash
brew tap mduhanfindikci/tap
brew install --cask exis
```

The Homebrew Cask verifies the release `SHA-256` checksum against GitHub Releases. Note that macOS Gatekeeper evaluates downloaded bundles according to their Developer ID signature and notarization ticket; Homebrew does **not** bypass macOS Gatekeeper for unsigned/ad-hoc builds.

### Option 2: Direct Download (`.dmg`)

1. Download **`EXIS-v<latest>-AppleSilicon.dmg`** and **`SHA256SUMS.txt`** from [GitHub Releases](https://github.com/mduhanfindikci/exis/releases/latest).
2. Verify integrity (recommended):
   ```bash
   shasum -a 256 -c SHA256SUMS.txt
   ```
3. Open the `.dmg` and drag **EXIS.app** to **Applications**.

#### Signing & Notarization Status

`build-exis.sh` supports full Apple **Developer ID Application** inside-out signing, Hardened Runtime (`--options runtime`), `notarytool` notarization, and `stapler` stapling via CI/local environment variables. Until an Apple Developer ID certificate is provisioned in release secrets, builds are ad-hoc signed open-source artifacts and macOS Gatekeeper will warn on first launch — inspect the source code and `SHA256SUMS.txt` / SLSA provenance before allowing via **System Settings → Privacy & Security → Open Anyway**.

## Clean Uninstall

```bash
./scripts/uninstall-exis.sh
```

Or remove manually: quit EXIS, delete `/Applications/EXIS.app`, `~/Library/LaunchAgents/com.mduhanfindikci.exis.plist`, and `~/.config/exis`. If you previously installed a legacy fan helper, remove `/Library/Application Support/EXIS/exis-fan-helper` via **Fan Control → Remove Helper** (or see [SECURITY.md](SECURITY.md)).

## Build from Source

```bash
git clone https://github.com/mduhanfindikci/exis.git
cd exis
./build-exis.sh
```

## Security, Privacy, Legal & Licenses

- Security architecture, privilege model & vulnerability reporting: [SECURITY.md](SECURITY.md)
- Privacy policy & KVKK disclosure: [PRIVACY.md](PRIVACY.md)
- Terms of use & hardware risk notice: [TERMS.md](TERMS.md)
- Third-party open-source licenses (including MPL-2.0): [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md)
- Hardware compatibility & verification: [COMPATIBILITY.md](COMPATIBILITY.md)
- Release history: [CHANGELOG.md](CHANGELOG.md)
- Contributing guidelines: [CONTRIBUTING.md](CONTRIBUTING.md)

## License & Trademarks

Released under the [MIT License](LICENSE) (*"AS IS"*, without warranty).

*Apple, macOS, Mac, and Apple Silicon are trademarks of Apple Inc. EXIS is an independent open-source project.*
