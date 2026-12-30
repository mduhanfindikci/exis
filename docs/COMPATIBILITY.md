# Apple Silicon Hardware Compatibility & Verification Matrix (`docs/COMPATIBILITY.md`)

EXIS targets **Apple Silicon (`arm64`)** Macs running **macOS 13.0 (Ventura) through macOS 27+** using runtime hardware discovery (zero hardcoded chip-model branches). Intel (`x86_64`) Macs are not supported.

---

## 1. Honest Verification Matrix

Only hardware models tested directly on physical silicon by the maintainer appear in the **Hardware-Verified** table. Every other Apple Silicon generation and macOS version is separated honestly into the **Unit / Simulation Tested Only** table until real hardware verification output is logged.

### A. Physically Tested on Real Hardware

| Mac Model | Chip | RAM | macOS Tested | Verification Date | Telemetry Verified | Hardware / Runtime Status |
| :--- | :--- | :---: | :--- | :---: | :--- | :--- |
| **Mac mini** | Apple M4 | 16 GB | macOS 26.7.4 | 2026-12-26 | Mach `host_statistics64` RAM, Metal `recommendedMaxWorkingSetSize`, AppleSMC + IOKit sensors (exact 4P+6E cores), `AGXAccelerator` GPU telemetry, `AppleSmartBattery` cleanly `Unsupported`, Storage & LaunchAgents scanners | Zero-Root Read-Only (`v2.6.0` verified with 5h+ continuous run; fan writes disabled per `docs/SECURITY_DAEMON_RFC.md`) |

### B. Not Yet Physically Tested (Verified by Pure-Rust Unit & Simulation Tests Only)

| Mac Family / Generation | Chip / OS Coverage | Runtime Discovery Guarantee | Unit / Simulation Coverage | Physical Test Status |
| :--- | :--- | :--- | :--- | :--- |
| **MacBook Air (Fanless)** | M1 / M2 / M3 / M4 / M5+ | Discovers `FNum = 0` at runtime → `ThermalCapabilities { has_fans: false, passive_cooling: true }`, `primary_fan_rpm_metric = Metric::Unsupported` (never fake `0 RPM`) | `fanless_macbook_air_reports_passive_cooling_and_unsupported_rpm` | **Not yet tested on device** |
| **Mac mini** | M1 / M2 / M2 Pro / M4 Pro / M5+ | Dynamic `#KEY` SMC scan + IOKit HID fallback + Metal working set query | `future_apple_silicon_unknown_keys_and_large_core_counts_never_panic` | **Not yet tested on device** |
| **MacBook Pro 14" / 16"** | M1–M5+ (Base / Pro / Max) | Multi-fan `FNum` discovery (`Left Fan` / `Right Fan`) with per-fan `Metric<u32>` | `build_runtime_fan_readings`, `multi_fan_*` | **Not yet tested on device** |
| **Mac Studio / Mac Pro** | M1–M5+ (Max / Ultra) | High core counts (up to 16 E-cores + 24 P-cores + 16 GPU clusters) discovered dynamically | `future_apple_silicon_unknown_keys_and_large_core_counts_never_panic` | **Not yet tested on device** |
| **iMac 24"** | M1 / M3 / M4 / M5+ | Dynamic `#KEY` SMC + Metal `recommendedMaxWorkingSetSize` | `exis-core` + `exis-macos` | **Not yet tested on device** |
| **macOS Releases** | macOS 13 (Ventura), 14 (Sonoma), 15 (Sequoia), 26, 27+ | `LSMinimumSystemVersion = 13.0`; CI builds & smoke-tests on GitHub Actions `macos-latest` (`arm64`) | Automated CI `macos-latest` (`macos-26`) + local macOS 26.7.4 | macOS 13 / 14 / 27+ **not yet tested on device** |

> **Zero-Panic Guarantee:** Unknown future AppleSMC FourCC keys, missing or corrupt sensor values (`NaN`, out-of-range), missing `F*Mn`/`F*Mx` registers, and missing Metal devices degrade gracefully to `Metric::Unavailable(reason)` or `Metric::Unsupported` — never `panic!` and never fake `0`.

---

## 2. Activity Monitor Side-by-Side Memory Comparison Protocol

EXIS computes memory in one shared function (`exis_core::memory::compute_memory` fed by `exis_macos::vm_stats::read_system_memory` via Mach `host_statistics64(HOST_VM_INFO64)`):

- `App Memory = (Anonymous - Purgeable) * page_size`
- `Memory Used = (Anonymous - Purgeable + Wired + Compressed) * page_size`
- `Available (Free) = Total - Memory Used`

### How to Cross-Check on Your Mac (Target Delta: `< ~0.5 GB`)
1. Open macOS **Activity Monitor** (`/System/Applications/Utilities/Activity Monitor.app`) and select the **Memory** tab.
2. Open **EXIS** side by side on the **Overview** section (and optionally open **Diagnostics → System Diagnostic Report** to see the full memory breakdown).
3. Wait 5 seconds for both apps to settle under steady load, then compare:
   - **Activity Monitor → Memory Used** vs **EXIS → Memory** (`used_bytes`)
   - **Activity Monitor → Swap Used** vs **EXIS → Swap**
   - Confirm **`Used + Available == Total`** in EXIS Overview (exact invariant).
4. Optional CLI cross-check (zero root privileges):
   ```bash
   ./scripts/verify-telemetry.sh
   ```
5. Note on small `~0.1–0.5 GB` jitter: Activity Monitor and EXIS sample the kernel VM counters on independent 1–3s intervals, and macOS dynamically reclaims purgeable/file-backed caches between samples. A sustained difference above `0.5 GB` should be filed as a bug with `./scripts/verify-telemetry.sh` output.

---

## 3. Official Apple Developer API References

- `host_statistics64`: https://developer.apple.com/documentation/kernel/1502863-host_statistics64
- `vm_statistics64`: https://developer.apple.com/documentation/kernel/vm_statistics64
- `MTLDevice.recommendedMaxWorkingSetSize`: https://developer.apple.com/documentation/metal/mtldevice/recommendedmaxworkingsetsize
- `MTLDevice.hasUnifiedMemory`: https://developer.apple.com/documentation/metal/mtldevice/hasunifiedmemory
