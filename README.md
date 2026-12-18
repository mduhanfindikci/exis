# ollama-guard

A lightweight, fast macOS **CLI & Menu Bar** tool written in **Rust** to monitor unified memory, SSD swap usage, top RAM-consuming applications, and active local **Ollama** models in real time.

Built specifically for **16GB RAM / 256GB SSD Apple Silicon Macs** running local LLMs (e.g., Gemma 4, Qwen) to help prevent memory bottlenecks and unnecessary SSD swap wear.

<p align="center">
  <img src="assets/menubar.png" alt="ollama-guard macOS Menu Bar" width="340" />
</p>

## Features

- **macOS Menu Bar Mode (`--bar`):** Lives right next to your Wi-Fi icon with live RAM percentage (`🟢 52%`), auto-refreshing every 3 seconds with a full dropdown breakdown.
- **Live Terminal Watch (`--watch`):** Continuously refreshes system metrics in your terminal every 2 seconds.
- **Unified Memory & Swap Tracking:** Shows exact RAM usage, available memory, and SSD swap pressure.
- **Live Ollama Integration:** Queries the local Ollama API (`localhost:11434/api/ps`) to list currently loaded models and their memory/VRAM footprint.
- **Top 5 RAM Consumers:** Aggregates running processes by name so you instantly see which apps to close before loading a large model.

## Usage

```bash
# Instant CLI snapshot
ollama-guard

# Live terminal monitoring (refreshes every 2s)
ollama-guard --watch

# Run in macOS Menu Bar next to Wi-Fi (refreshes every 3s)
nohup ollama-guard --bar >/dev/null 2>&1 &
```

## Example CLI Output

```text
=== OLLAMA GUARD (macOS Bellek & Yerel AI Takibi) ===

[Sistem Belleği]
  RAM  : 8.28 GB / 16.00 GB (51.7% dolu) | Boşta: 7.56 GB
  Swap : 0 MB / 0 MB

[Yerel Ollama Servisi]
  ● Servis aktif, şu an RAM'de yüklü model yok.

[En Çok RAM Kullanan 5 Uygulama]
  1. Google Chrome Helper (Renderer)  1.20 GB
  2. Ollama                           674 MB
  3. Google Chrome                    447 MB
  4. mdworker_shared                  404 MB
  5. WindowServer                     312 MB

[Durum Değerlendirmesi]
  RAHAT: Sistem ferah. Yerel yapay zeka modeli çalıştırmak için uygun.
```

## Installation

Requires [Rust & Cargo](https://rustup.rs/) on macOS:

```bash
git clone https://github.com/mduhanfindikci/ollama-guard.git
cd ollama-guard
cargo install --path .
```

## Tech Stack

- **Rust** (`sysinfo`, `ureq`, `serde`, `colored`, `tao`, `tray-icon`)
- **Ollama Local REST API**
