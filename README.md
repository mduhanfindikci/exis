# ollama-guard

A lightweight, native macOS **Menu Bar & CLI Cockpit** written in **Rust** for Apple Silicon Macs running local LLMs with **Ollama**.

Built specifically for **16GB RAM / 256GB SSD Macs** to monitor unified memory, protect SSD health from heavy swap pressure, check which installed models fit in RAM, and unload active models in one click.

<p align="center">
  <img src="assets/menubar.png" alt="ollama-guard macOS Menu Bar" width="380" />
</p>

## Why ollama-guard?

Standard RAM monitors don't know anything about your local AI workflow. `ollama-guard` bridges macOS system telemetry with the Ollama local API:

- **One-Click Model Unload:** Instantly evict loaded models from RAM/VRAM (`keep_alive: 0`) without shutting down Ollama — reclaiming 8–10 GB of memory in a second.
- **Live Model Fit Advisor:** Scans your installed Ollama models (`/api/tags`) and compares them against your real-time free memory (`✅ Fits easily` / `⚠️ Swap risk` / `❌ Low RAM`).
- **SSD Swap Protection Alerts:** Sends native macOS notifications when SSD swap exceeds **1.5 GB** or RAM exceeds **88%**.
- **Native macOS Menu Bar (`--bar`):** Lives next to your Wi-Fi icon (`🟢 52% · 1 AI`), auto-refreshing every 3 seconds with RAM bar, CPU %, SSD free space, and quick Activity Monitor shortcut.
- **Smart Process Grouping:** Aggregates multi-process apps (like Chrome Helper renderers) into clean single-app totals.
- **Bilingual Support:** English by default, with built-in Turkish support (`--tr` / `--en`).

## Usage

```bash
# Instant CLI cockpit snapshot
ollama-guard

# Live terminal monitoring (refreshes every 2s)
ollama-guard --watch

# Unload all active Ollama models from RAM immediately
ollama-guard --unload

# Run in macOS Menu Bar (refreshes every 3s)
nohup ollama-guard --bar >/dev/null 2>&1 &

# Force Turkish or English output
ollama-guard --bar --tr
ollama-guard --en
```

## Example CLI Output

```text
=== OLLAMA GUARD v0.3 (macOS Memory & Local AI Cockpit) ===

[System Resources]
  RAM  : [███████░░░░░░░] 50.4%  (8.06 GB / 16.00 GB | Free: 7.51 GB)
  Swap : 0 MB / 0 MB   |   CPU: 14%   |   SSD Free: 142.30 GB / 228.27 GB

[Local Ollama Service]
  ● Service running, no model currently loaded in RAM.

[Installed Models — RAM Fit Advisor]
  • gemma4:12b                 8.10 GB    ! Swap risk
  • qwen2.5:7b                 4.70 GB    ✓ Fits easily

[Top 5 RAM Consumers]
  1. Google Chrome                2.51 GB
  2. Ollama                       309 MB
  3. Visual Studio Code           404 MB
  4. mdworker_shared              312 MB
  5. WindowServer                 248 MB

[Health Verdict]
  SAFE: System is healthy and ready for local LLM workloads.
```

## Installation

Requires [Rust & Cargo](https://rustup.rs/) on macOS:

```bash
git clone https://github.com/mduhanfindikci/ollama-guard.git
cd ollama-guard
cargo install --path .
```

## Tech Stack

- **Rust** (`sysinfo`, `ureq`, `serde`, `serde_json`, `colored`, `tao`, `tray-icon`)
- **Ollama Local REST API** (`/api/ps`, `/api/tags`, `/api/generate`)

## System Requirements & Compatibility

| Requirement | Support |
| :--- | :--- |
| **OS** | macOS 12 Monterey or later (macOS 14 Sonoma+ recommended for local Ollama) |
| **Architecture** | **Apple Silicon** (`M1` / `M2` / `M3` / `M4` — primary target) & **Intel Mac** (`x86_64`, via source build) |
| **Footprint** | ~10–15 MB RAM, ~3 MB binary |
| **Build Tools** | Rust & Cargo (`rustup.rs`) |
