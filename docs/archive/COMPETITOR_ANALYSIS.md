# EXIS — Reference Landscape & Positioning Analysis (Archived — Phase 5)

> **Archived Historical Reference:** Written during Phase 5 product positioning. See [`README.md`](../../README.md) and [`docs/SPEC.md`](../SPEC.md) for the active `v2.6.0` product specification.

This document benchmarks five respected macOS and local-AI tools (without copying any code or visuals) to define EXIS's distinct engineering focus.

## Reference Comparison

| Reference Tool | Strengths | Gaps for Local AI on Apple Silicon | Original Takeaway for EXIS |
| :--- | :--- | :--- | :--- |
| **exelban/stats** | Lightweight native macOS menu bar utility, clean Light/Dark AppKit polish, live hardware sensors. | No local LLM awareness (KV cache sizing, Metal AI budget, active Ollama/MLX models, or swap diagnostics). | Single-source RAM telemetry (`host_statistics64`) shared identically between Menu Bar and main window; calm neutral surfaces and `tabular-nums`. |
| **llmfit** | Transparent hardware-to-model quantization fit estimation. | Static/CLI-oriented; does not track live macOS memory pressure, Metal `recommendedMaxWorkingSetSize`, swap growth, or disk model inventories. | Exact `Total ≈ Weights + KV + Overhead` + Metal working-set diagnosis (**Comfortable / Tight / Does Not Fit**) with one concrete actionable recommendation. |
| **LM Studio** | Smooth desktop workflow for running GGUF and Apple Silicon MLX models with a local OpenAI-compatible server. | Heavy Electron shell; manages only its own model directory and does not unify Ollama/Hugging Face disk usage, shared blobs, or system thermals. | Unified multi-provider inventory (Ollama, LM Studio, MLX/HF, local GGUF, loopback OpenAI) with real disk path inspection (`Symlink → Target`) and shared-blob `ref_count` protection. |
| **Ollama** | Ubiquitous local LLM runtime and clean localhost HTTP API (`/api/tags`, `/api/ps`, `/api/show`). | Default `f16` KV cache and LaunchAgent env vars are opaque to most users; no built-in before/after benchmark correlation or plist rollback journal. | Reproducible **Measure → Recommend → Apply → Re-Measure** workflow backed by `exis-bench` and SHA-256 `0700` transactional rollback (`journal.jsonl`). |
| **Pearcleaner** | Transparent macOS uninstaller listing exact user Library leftovers prior to removal. | General-purpose uninstaller; unaware of shared LLM blob reference counts or restoring EXIS-modified Ollama settings. | Single-source `ExisPaths` zero-leftover uninstaller that restores EXIS tuning backups first and strictly isolates user AI model directories as protected. |

## EXIS Product Identity

EXIS combines these insights into one lightweight, **93.1% Rust**, zero-root macOS cockpit built around three promises:
1. **3-Second Clarity** (single-source RAM, Metal GPU budget, loaded model, thermal state — zero fake `0` fallbacks).
2. **Measurable Speed & Efficiency** (KV fit math, reproducible `tok/s` + TTFT + swap + thermal benchmarks, 5 speed/low-token profiles, 100% reversible transactions).
3. **Zero Fear, Zero Leftovers** (100% offline default, `PathGuard` + `ref_count` safe delete, and zero-leftover self-uninstaller).
