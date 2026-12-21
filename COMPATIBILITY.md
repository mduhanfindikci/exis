# Hardware Compatibility & Verification Matrix

EXIS is compiled natively for **Apple Silicon (`arm64`)** macOS systems. Intel (`x86_64`) Macs are not supported.

## Support Status

| Mac Family | Apple Silicon Generations | Thermal & Memory Telemetry | Fan Control Mode | Status |
| :--- | :--- | :---: | :--- | :--- |
| **Mac mini** | M4 (16 GB) | Verified (AppleSMC + IOKit) | 1 fan · hardware `F0Mn`/`F0Mx` + crash-safe watchdog | **Hardware-Verified** |
| **Mac mini** | M1 / M2 / M2 Pro / M4 Pro | Supported | 1 fan · dynamic `FNum` & hardware RPM bounds | Architecture-Supported |
| **MacBook Air** | M1 / M2 / M3 / M4 | Supported | **Fanless (0 fans)** — automatic Read-Only mode; helper install disabled | Architecture-Supported |
| **MacBook Pro 14"/16"** | M1–M4 (Base / Pro / Max) | Supported | 1–2 fans (`F0`–`F1`) · dynamic `FNum` & hardware RPM bounds | Architecture-Supported |
| **Mac Studio / Mac Pro** | M1–M4 (Max / Ultra) | Supported | Multi-fan (`F0`–`F3` allowlist) · hardware RPM bounds | Architecture-Supported |
| **iMac 24"** | M1 / M3 / M4 | Supported | 1–2 fans · dynamic `FNum` & hardware RPM bounds | Architecture-Supported |

> **Honesty Note:** Only models marked **Hardware-Verified** have been directly tested on physical hardware by the maintainer. All other Apple Silicon models rely on dynamic `FNum` fan enumeration, model-specific `F*Mn`/`F*Mx` fail-closed RPM clamping, and IOKit/AppleSMC sensor discovery.

## macOS Requirements

- **Minimum recommended:** macOS 13 (Ventura) or newer on Apple Silicon (`arm64`).
- **CI & primary test target:** Latest GitHub Actions `macos-latest` (Apple Silicon) + local macOS Sequoia/Tahoe.

## Cross-Checking EXIS Readings on Your Mac

Run the zero-root verification script to compare EXIS UI numbers against native macOS `sysctl` and `vm_stat` output:

```bash
./scripts/verify-telemetry.sh
```

To help upgrade your Mac model from *Architecture-Supported* to *Hardware-Verified*, open a GitHub issue with the output of `./scripts/verify-telemetry.sh` and note whether sensors and fan modes behave as expected.
