# EXIS — Apple HIG Wireframes (Archived — Pre-v2.6.0)

> **Archived Historical Reference:** These text wireframes capture the early Phase 5 top-bar layout prior to the `v2.6.0` macOS System Settings sidebar redesign (`Overview / Models / Cleanup / AI Tuning / System / Diagnostics`). See [`docs/DESIGN_SYSTEM.md`](../DESIGN_SYSTEM.md) for the current layout.

All screens follow [`docs/DESIGN_SYSTEM.md`](../DESIGN_SYSTEM.md):
- **Grid:** Strict 8 px spacing rhythm (`8 / 16 / 24 px`).
- **Typography:** System font stack (`-apple-system`, SF Pro / SF Mono) with `font-variant-numeric: tabular-nums` on every numeric value.
- **Color & Surfaces:** Native macOS semantic surfaces (`window`, `sidebar`, `control`, `1px hairline`). Status accents appear strictly for semantic state (Green = Comfortable/Healthy, Amber = Tight/Caution, Red = Does Not Fit/Critical).
- **Mandatory 3 States:** Every view explicitly defines **Loading**, **Empty**, and **Error** states in both EN and TR.

---

## 1. 30-Second Read-Only Onboarding (Hardware Mirror)

> Zero sign-in, zero email, zero multi-step marketing tour, and zero administrator prompts on launch.

```text
+------------------------------------------------------------------------------+
| EXIS — Local AI & System Cockpit for Apple Silicon       [TR/EN] [Cockpit]   |
+------------------------------------------------------------------------------+
| [0-3s Loading]: Reading memory, Metal GPU budget, sensors & local AI dirs... |
|                                                                              |
| [3-10s Hardware Mirror — 24px outer padding, 16px card padding]              |
| +--------------------------------------------------------------------------+ |
| | Hardware Mirror                                          [100% Offline]  | |
| | Apple M4: 16.00 GB  |  Metal GPU Budget: 10.7 GB  |  Real Free: 6.40 GB  | |
| | Recommended class: 7B-8B (Q4) Comfortable · 14B (Q4) Tight (q8_0 KV)     | |
| +--------------------------------------------------------------------------+ |
|                                                                              |
| [10-20s Primary Finding — Strict Priority A > B > C]                         |
| +--------------------------------------------------------------------------+ |
| | Scenario A (#1): Legacy setuid helper found -> [Remove] [Restore Auto]   | |
| | Scenario B (#2): N verified models (X GB net) -> [View Model Map]        | |
| | Scenario C (#3): Clean Mac starter recommendation -> [Open Cockpit]      | |
| +--------------------------------------------------------------------------+ |
| [Error State]: Technical cause + [Retry]                                     |
+------------------------------------------------------------------------------+
```

---

## 2. Cockpit (3-Second Clarity Hierarchy)

> Reading order in 3 seconds: `1. Memory -> 2. Loaded Model -> 3. Thermal -> 4. Local Savings / Alert`.

```text
+------------------------------------------------------------------------------+
| EXIS [M4 · 16 GB]   [Cockpit] [Models] [AI Settings] [Fan] [Prefs] [Debug]   |
+------------------------------------------------------------------------------+
| 1. UNIFIED MEMORY (host_statistics64)     | 2. LOADED MODELS & AI ENGINES    |
|    61.4%  9.82 GB / 16.00 GB    [Normal]  |    Ollama · llama3.1:8b (4.9 GB) |
|    Free: 6.18 GB · Swap: 0 B              |    [Unload Active] [Clean...]    |
|    Metal GPU Budget: 10.7 GB              |                                  |
+-------------------------------------------+----------------------------------+
| 3. TEMPERATURE & COOLING     [Zero-Root]  | 4. ESTIMATED CLOUD API SAVINGS   |
|    44.2 °C · GPU: 41.8 °C                 |    (Optional · 100% Local)       |
|    Fan 0: 1002 RPM (1000-4900)            |    $0.00 (updates after bench)   |
+-------------------------------------------+----------------------------------+
| TOP MEMORY CONSUMERS                      | TEMPERATURE SENSORS              |
| 1. Google Chrome       1.42 GB   [Quit]   | CPU Core Average        44.2 °C  |
| 2. Visual Studio Code  0.98 GB   [Quit]   | GPU Cluster Average     41.8 °C  |
+-------------------------------------------+----------------------------------+
| ● Live · 100% Offline · 3s                    [Hide to Menu Bar] [Prefs]     |
+------------------------------------------------------------------------------+
```

---

## 3. Models (Unified Inventory, Path Inspector & Safe Delete)

```text
+------------------------------------------------------------------------------+
| UNIFIED MODEL INVENTORY                       [4 · 18.6 GB net]  [Refresh]   |
+------------------------------------------------------------------------------+
| llama3.1:8b            Ollama · 4.9 GB · Q4_K_M                              |
|   [Loaded] [Path] [Fit] [Trash / Delete] [Clean Delete]                      |
| mlx-community/Gemma-3  MLX / HF · 5.3 GB · 2.1 GB net · 4-bit                |
|   [On Disk] [Path] [Fit] [Trash / Delete] [Clean Delete]                     |
+------------------------------------------------------------------------------+
| FIT DIAGNOSIS (when [Fit] clicked): [Comfortable | Tight | Does Not Fit]     |
| Weights + KV + Overhead vs. Effective Budget + Single Actionable Tip         |
+------------------------------------------------------------------------------+
| FILE PATH INSPECTOR                         [Reveal in Finder] [Copy Path]   |
| ~/.cache/huggingface/hub/models--.../snapshots/abc/model.safetensors         |
|   -> ~/.cache/huggingface/hub/models--.../blobs/9f8e... (3.2 GB)             |
+------------------------------------------------------------------------------+
| SAFE / DOUBLE-CONFIRMED CLEAN DELETE MODAL                                   |
| - Exact paths to remove + net reclaimable bytes                              |
| - Preserved shared blobs (ref_count > 1) and referencing models              |
| - [ ] Second confirmation checkbox (Clean Delete only)                       |
+------------------------------------------------------------------------------+
```
