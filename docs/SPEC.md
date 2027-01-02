# EXIS Technical Specification (`docs/SPEC.md`)

- **Identifier:** `com.mduhanfindikci.exis`
- **Current Release:** `v2.6.1`
- **Target Platform:** Apple Silicon (`arm64`) Macs running macOS 13.0+ (Ventura and later). Intel (`x86_64`) Macs are not supported.
- **License:** MIT — open-source, zero accounts, zero paywalls, zero cloud telemetry.

---

## 1. Current Architecture (`v2.6.1` — Implemented)

EXIS is implemented as a modular Cargo workspace (**92.4% Rust** across `crates/`, `app/src-tauri/src/`, and `app/frontend/`) wrapped in a thin Tauri v2 macOS shell:

```text
exis/
├─ Cargo.toml                     # Workspace root (single source of version)
├─ AGENTS.md                      # Engineering constitution & mandatory quality gates
├─ crates/
│  ├─ exis-core/                  # Pure Rust: Metric<T>, RAM formula, KV/MLX fit, optimizer, storage types, sparklines, PathGuard, ref_count, TransactionEngine
│  ├─ exis-macos/                 # macOS FFI: host_statistics64, Metal working set, SMC/IOKit sensors, Battery, Storage/Leftovers, LaunchAgents, Trash, legacy helper audit, ExisPaths
│  ├─ exis-providers/             # ModelProvider trait: Ollama, LM Studio, MLX/HF, GGUF header validator, loopback OpenAI
│  ├─ exis-bench/                 # Reproducible tok/s, TTFT, GPU offload %, swap, thermal & response-preview benchmark runner
│  └─ exis-ui/                    # Pure-Rust Apple HIG view renderer (EN/TR, 30s onboarding, 6 sidebar sections, inline SVG sparklines, ARIA)
├─ app/
│  ├─ src-tauri/                  # Thin Tauri v2 macOS shell, menu bar tray, async spawn_blocking IPC, strict CSP
│  └─ frontend/                   # Apple HIG CSS tokens + thin CSP-strict DOM event bridge (zero inline scripts/styles)
├─ docs/                          # Active specs, compatibility matrix, RFCs & historical archive
├─ packaging/homebrew/            # Homebrew Cask template
└─ scripts/                       # verify.sh, release-check.sh, uninstall-exis.sh, verify-telemetry.sh
```

Non-Rust code (`7.6%`) consists strictly of static Apple HIG CSS tokens (`app/frontend/style.css`), minimal modal markup (`app/frontend/index.html`), and a thin CSP-strict event bridge (`app/frontend/app.js`).

---

## 2. Implemented Core Contracts (`v2.6.1`)

### 2.1 `Metric<T>` — Zero Fake `0` Fallbacks
Every hardware or telemetry reading uses `exis_core::Metric<T>`:
- `Metric::Value(T)` — verified reading
- `Metric::Unavailable(reason)` — hardware expected, but read failed or timed out
- `Metric::Unsupported` — hardware does not exist on this Mac (e.g., battery on Mac mini / Studio, fans on MacBook Air)

Unreadable metrics never render as `0`, `0 °C`, or `0%`.

### 2.2 Single-Source Unified Memory (`exis-core::memory` + `exis-macos::vm_stats`)
Menu bar, Overview, Clean Memory delta, Benchmarks, and Diagnostics all call one shared function backed by Mach `host_statistics64(HOST_VM_INFO64)`:
- `used_bytes = (internal_page_count - purgeable_count + wire_count + compressor_page_count) * page_size`
- `available_bytes = total_bytes.saturating_sub(used_bytes)`
- `used_pct = (used_bytes as f64 / total_bytes as f64) * 100.0`

### 2.3 GPU Budget, Model Fit & GGUF / MLX Calculator (`exis-core::kv_estimator`, `exis-core::storage`, `exis-macos::metal`)
- GPU AI memory budget reads Metal `MTLDevice.recommendedMaxWorkingSetSize` (`https://developer.apple.com/documentation/metal/mtldevice/recommendedmaxworkingsetsize`).
- Exact KV memory estimate: `KV = 2 * layers * context * kv_heads * head_dim * bytes_per_elem * parallel`.
- Classifies models as **Comfortable / Tight / Does Not Fit** with one concrete recommendation, plus an interactive **GGUF Q4 vs. Apple MLX 4-bit** context comparison matrix (`4K–32K`).

### 2.4 Universal Local Model Providers & Safe Deletion (`exis-providers`, `path_guard`, `ref_count`)
- Unified `ModelProvider` trait covering Ollama, LM Studio, MLX / Hugging Face Hub (`snapshots/` symlinks separated from `blobs/`), llama.cpp / Jan / GPT4All / KoboldCpp (header-verified GGUF / safetensors), and loopback OpenAI endpoints.
- Safe Delete (Ollama `/api/delete` or macOS Trash) by default; double-confirmed Clean Delete enforces `PathGuard` (allowlisted roots, `canonicalize()`, traversal/wildcard/symlink-escape rejection) and shared-blob reference counting (`ref_count > 1`).

### 2.5 Zero-Root Storage Cleanup & Application Leftovers (`exis-macos::storage`, `exis-macos::trash`)
- Scans allowlisted developer/AI caches, 500 MB+ files in `~/Downloads` & `~/Desktop`, and non-Apple `/Applications/*.app` leftovers under `~/Library`.
- Every cleanup requires explicit modal confirmation, passes `PathGuard`, and moves items **strictly to macOS Trash** (`NSFileManager.trashItemAtURL`). Never runs blind `rm -rf` and never deletes installed AI model weights.

### 2.6 AI Tuning, Live Prompt Benchmarks & Atomic Reversibility (`exis-bench`, `exis-core::transaction`, `exis-macos::launch_agents`)
- Five speed & memory profiles + advanced Ollama settings + live custom prompt & Before/After benchmark (`tok/s`, TTFT, GPU offload %, swap delta, response preview).
- User-only `~/Library/LaunchAgents` enable/disable manager (rejects symlinks and `com.apple.*`).
- Every configuration edit goes through `TransactionEngine`: `0700` SHA-256 backup snapshot → Old/New diff → temp file + `sync_all()` + atomic `rename()` → health check auto-rollback → centralized `journal.jsonl` undo/restore under **System → Backups & Rollback**.

### 2.7 Privacy, Security & Zero-Leftover Self-Uninstaller (`ExisPaths`)
- **100% offline by default:** All HTTP requests are restricted in code to `127.0.0.1` / `localhost` / `[::1]`.
- **Zero-root execution:** Legacy `setuid` fan helper installation and all `set`/`watch` writes are disabled fail-closed across every layer; `EXIS.app` bundles only the `exis` executable. Passive detection + confirmed safe removal remains active for older on-disk helpers.
- **Zero-leftover uninstall:** Single-source `ExisPaths` removes only EXIS-owned locations via **Cleanup → Completely Uninstall EXIS** or `./scripts/uninstall-exis.sh`, restoring tuning backups first and protecting user AI model directories.

---

## 3. Future / RFC Scope (Not Active in `v2.6.1`)

The following items are **intentionally inactive** in `v2.6.1` and tracked strictly as future RFCs pending external prerequisites:

1. **Privileged Fan Control Daemon ([`docs/SECURITY_DAEMON_RFC.md`](SECURITY_DAEMON_RFC.md)):** Gated on Apple Developer ID provisioning (`SMAppService` LaunchDaemon + XPC with kernel-enforced audit-token code-signing verification via `NSXPCListener.setConnectionCodeSigningRequirement(_:)`). Not active in `v2.6.1`.
2. **Signed Auto-Updater ([`SECURITY.md`](../SECURITY.md)):** Gated on Apple Developer ID notarization + pinned offline Ed25519 (`minisign`) verification via `tauri-plugin-updater`. Not active in `v2.6.1`.
3. **Apple Developer ID Notarization & Stapling (`scripts/release-check.sh`):** Pipeline support is built into `build-exis.sh` and `release.yml`, awaiting Apple Developer ID credentials in GitHub Secrets. Current releases are ad-hoc signed with SHA-256 + SLSA Build Provenance attestations.
