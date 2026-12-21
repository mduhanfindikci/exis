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
- **Safe Fan Control & 3-Stage Soft Thermal Guard:**
  - Works out of the box in **read-only mode** and adapts automatically to fanless MacBook Air models.
  - Optional one-time `exis-fan-helper` installation enables fixed RPM, sensor-based curves, and custom profiles.
  - **Soft Thermal Guard:** Ramps fan speed gradually (`+300 RPM` steps) above your chosen threshold (`95°C` / `90°C` / `98°C`), settles at a quiet **2000 RPM equilibrium floor**, and returns to your profile once the workload ends.
  - **Hard Safety Locks:** Hardware minimum RPM floor, mandatory **100°C** emergency cooling with hysteresis, and automatic restore to **macOS Automatic** on app quit.
- **Local AI Awareness & Ollama Tuning:** Detects **Ollama**, **LM Studio**, **llama.cpp**, **Apple MLX**, **Jan**, and **ComfyUI** on `127.0.0.1`, with KV-cache-aware model fit calculation and `LaunchAgent` plist sync.
- **Native macOS Experience:** Monochrome Retina template menu bar icon, Light/Dark Graphite theme, full **English & Turkish** localization, and macOS shortcuts (`⌘1–6`, `⌘R`, `⌘,`, `⌘W`).

## Real-World Thermal Benchmark

Measured on **Mac mini (Apple M4 · 16 GB)** under sustained heavy GPU/CPU load:

| Cooling State | Peak Chip Temperature | Acoustics |
| :--- | :---: | :--- |
| Stock macOS curve (delayed ramp) | ~100°C | Late ramp after thermal soak |
| EXIS 2000 RPM steady equilibrium | ~80–86°C | Quiet, steady airflow |

## Installation

### Option 1: Homebrew (Recommended — No Gatekeeper Prompt)

```bash
brew tap mduhanfindikci/tap
brew trust mduhanfindikci/tap
brew install --cask exis
```

The Homebrew Cask verifies the release `SHA-256` checksum and clears the macOS quarantine flag automatically during installation.

### Option 2: Direct Download (`.dmg`)

1. Download **`EXIS-v<latest>-AppleSilicon.dmg`** and **`SHA256SUMS.txt`** from [GitHub Releases](https://github.com/mduhanfindikci/exis/releases/latest).
2. Verify integrity (recommended):
   ```bash
   shasum -a 256 -c SHA256SUMS.txt
   ```
3. Open the `.dmg` and drag **EXIS.app** to **Applications**.

#### First Launch Notice (Unsigned Open-Source Build)

EXIS is distributed as a free, ad-hoc signed open-source build without a paid Apple Developer notarization certificate. If macOS displays **"EXIS" Not Opened** after a manual `.dmg` download, do **not** click *Move to Trash*; click **Done**, then allow it using either method:

- **Terminal (fastest):**
  ```bash
  xattr -dr com.apple.quarantine /Applications/EXIS.app
  ```
- **System Settings:** Open **System Settings -> Privacy & Security**, scroll to the **Security** section, and click **Open Anyway** next to EXIS.

## Build from Source

```bash
git clone https://github.com/mduhanfindikci/exis.git
cd exis
./build-exis.sh
```

## Security, Changelog & Contributing

- Security architecture & vulnerability reporting: [SECURITY.md](SECURITY.md)
- Release history: [CHANGELOG.md](CHANGELOG.md)
- Contributing guidelines: [CONTRIBUTING.md](CONTRIBUTING.md)

## License & Trademarks

Released under the [MIT License](LICENSE) (*"AS IS"*, without warranty).

*Apple, macOS, Mac, and Apple Silicon are trademarks of Apple Inc. EXIS is an independent open-source project.*
