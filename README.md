# LocalAI Guard

**Native macOS Control Center for Apple Silicon Local AI & Hardware Telemetry** — built with **Rust**, **Tauri v2**, and direct **AppleSMC / IOKit** bindings.

Monitor unified memory, macOS memory pressure, GPU wired VRAM limits, per-core temperatures, fan RPM, active local AI engines (**Ollama, LM Studio, llama.cpp, Apple MLX, Jan, ComfyUI**), and thermal profiles from one lightweight desktop & menu bar utility — with automatic macOS Light/Dark appearance and zero Terminal setup.

![LocalAI Guard Cockpit](assets/cockpit.png)

## Key Features

- **Unified Memory & Live Telemetry:** Real-time RAM history chart, macOS Memory Pressure (`Normal / Warn / Critical`), Swap usage, GPU Wired VRAM limit, CPU load, and SSD free space.
- **Native Hardware Sensors (No `sudo`):** Direct AppleSMC / IOKit readings for `CPU Core Average`, Efficiency & Performance Cores, `GPU Clusters`, `Memory Proximity`, `Power Manager`, `APPLE SSD`, and live Fan RPM.
- **Fan Control & Automatic Cooling Triggers:** Switch between Automatic, Fixed RPM, Sensor-based curves, and custom saved profiles. Automatically ramp cooling when a local AI workload loads or under heavy system stress (`CPU >= 75%` or `Chip >= 70°C`).
- **Selective Memory Cleanup:** Safely quit background apps with an interactive confirmation sheet (standard macOS Quit signals) and unload active local AI models in one click.
- **Model Fit Advisor:** Real-time Q4 memory compatibility across popular local LLM sizes and installed Ollama models.
- **One-Click Ollama Tuning:** Manage `OLLAMA_FLASH_ATTENTION`, `OLLAMA_KV_CACHE_TYPE` (`f16 / q8_0 / q4_0`), `OLLAMA_KEEP_ALIVE`, `OLLAMA_MAX_LOADED_MODELS`, and `OLLAMA_NUM_PARALLEL` with live environment verification.
- **Port Scanner & Diagnostic Report:** Live latency checks for local AI ports (`11434`, `1234`, `8080`, `8000`, `8188`, `3000`) and one-click structured system report copy.
- **Native macOS Integration:** Automatic Light/Dark theme, customizable menu bar readout (`RAM %`, `°C/°F`, `RPM`, active AI count), right-click quick actions, and keyboard shortcuts (`⌘1-6`, `⌘R`, `⌘,`, `⌘W`).

## Screenshots

| Fan Control & Triggers | Model Fit Advisor |
| :---: | :---: |
| ![Fan Control](assets/fan-control.png) | ![Models](assets/models.png) |

| AI Runtime Tuning | Port Scanner & Report |
| :---: | :---: |
| ![AI Tuning](assets/ai-tuning.png) | ![Debug Report](assets/debug-report.png) |

| Preferences (General / Sensors / Menu Bar) |
| :---: |
| ![Preferences](assets/preferences.png) |

## Installation (Apple Silicon macOS)

1. Download **`LocalAI-Guard-v1.2.0-AppleSilicon.dmg`** from [GitHub Releases](https://github.com/mduhanfindikci/localai-guard/releases/latest).
2. Open the `.dmg` and drag **LocalAI Guard** into **Applications**.
3. Because this open-source build is not yet Apple-notarized, run this one-time command if macOS Gatekeeper blocks the first launch:

```bash
xattr -cr "/Applications/LocalAI Guard.app"
```

## Build from Source

```bash
git clone [https://github.com/mduhanfindikci/localai-guard.git](https://github.com/mduhanfindikci/localai-guard.git)
cd localai-guard
./build_v1.2.sh
```

## Security & Hardware Safety

Read [SECURITY.md](SECURITY.md) for full details on local-only execution, read-only default sensors, and the optional fan helper safety locks.

## License

MIT License — provided "as is" without warranty.
