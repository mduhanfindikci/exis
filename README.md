# LocalAI Guard

A lightweight, native macOS **Menu Bar & CLI Cockpit** written in **Rust** for anyone running Local AI on Apple Silicon Macs (**Ollama, LM Studio, llama.cpp, Apple MLX, Jan, and ComfyUI**).

Built to solve the real pain points of local LLM & AI workflows on **16GB+ Unified Memory Macs**: live RAM & SSD swap visibility, instant model fit estimation, multi-engine detection, and one-click memory recovery.

<p align="center">
  <img src="assets/menubar.png" alt="LocalAI Guard macOS Menu Bar" width="320" />
</p>

## Why LocalAI Guard?

Generic system monitors have no awareness of your local AI stack. **LocalAI Guard** combines native macOS telemetry with live local AI runtime detection in a ~3 MB Rust binary (~10 MB RAM):

- **Multi-Engine Auto-Detection:** Automatically detects active **Ollama**, **LM Studio**, **llama.cpp**, **Apple MLX**, **Jan**, and **ComfyUI** workloads in real time.
- **Universal Model Fit Advisor:** Checks your real-time free memory against common quantization tiers (**3B–4B**, **7B–8B**, **12B–14B**, **24B–32B Q4**) plus your installed Ollama models (`✅ Fits` / `⚠️ Swap risk` / `❌ Low RAM`).
- **One-Click Ollama RAM Unload (`--unload`):** Evict loaded Ollama models (`keep_alive: 0`) without shutting down the service — freeing 8–10 GB of RAM instantly.
- **SSD Swap Protection Alerts:** Sends native macOS notifications when SSD swap exceeds **1.5 GB** or RAM crosses **88%**, protecting your internal SSD from silent thrashing.
- **Compact Native Menu Bar (`--bar`):** Lives next to your Wi-Fi icon (`🟢 52% · 1 AI`), auto-refreshing every 3 seconds with CPU %, SSD free space, smart app grouping, and Activity Monitor shortcut.
- **Bilingual (EN / TR):** English by default, with native Turkish support (`--tr` / `--en`).

## Quick Install (Apple Silicon — No Rust Required)

Download the latest `localai-guard-v0.4.0-macos-arm64.tar.gz` from **[Releases](https://github.com/mduhanfindikci/localai-guard/releases)**, then run:

```bash
tar -xzf localai-guard-v0.4.0-macos-arm64.tar.gz
chmod +x localai-guard
xattr -d com.apple.quarantine ./localai-guard 2>/dev/null || true
./localai-guard --bar
```

### Build from Source (Rust & Cargo)

```bash
git clone https://github.com/mduhanfindikci/localai-guard.git
cd localai-guard
cargo install --path .
```

## Usage

```bash
# Instant CLI cockpit snapshot
localai-guard

# Live terminal monitoring (refreshes every 2s)
localai-guard --watch

# Unload active Ollama models from RAM immediately
localai-guard --unload

# Run in macOS Menu Bar (refreshes every 3s)
nohup localai-guard --bar >/dev/null 2>&1 &

# Force English or Turkish UI
localai-guard --bar --en
localai-guard --bar --tr
```

## System Requirements & Compatibility

| Requirement | Support |
| :--- | :--- |
| **OS** | macOS 12 Monterey or later (macOS 14 Sonoma+ recommended) |
| **Architecture** | **Apple Silicon** (`M1` / `M2` / `M3` / `M4` — primary target) & **Intel Mac** (`x86_64` via source build) |
| **Footprint** | ~10–15 MB RAM, ~3 MB binary |
| **Supported Engines** | Ollama, LM Studio, llama.cpp, Apple MLX, Jan, ComfyUI |

## Tech Stack

- **Rust** (`sysinfo`, `ureq`, `serde`, `serde_json`, `colored`, `tao`, `tray-icon`)
- **Local AI APIs & Process Telemetry** (Ollama REST API, OpenAI-compatible LM Studio API, ComfyUI API, macOS `osascript` notifications)
