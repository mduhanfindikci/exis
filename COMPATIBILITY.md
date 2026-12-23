# Hardware Compatibility & Verification Matrix

EXIS is compiled natively for **Apple Silicon (`arm64`)** macOS systems. Intel (`x86_64`) Macs are not supported.

## Support Status

| Mac Family | Apple Silicon Generations | Thermal & Memory Telemetry | Fan Control Mode | Status |
| :--- | :--- | :---: | :--- | :--- |
| **Mac mini** | M4 (16 GB) | Verified (AppleSMC + IOKit) | Read-Only RPM telemetry (fan writes disabled pending Developer ID `SMAppService` + XPC) | **Hardware-Verified** |
| **Mac mini** | M1 / M2 / M2 Pro / M4 Pro | Supported | Read-Only RPM telemetry | Architecture-Supported |
| **MacBook Air** | M1 / M2 / M3 / M4 | Supported | **Fanless (0 fans)** — Read-Only mode | Architecture-Supported |
| **MacBook Pro 14"/16"** | M1–M4 (Base / Pro / Max) | Supported | Read-Only RPM telemetry | Architecture-Supported |
| **Mac Studio / Mac Pro** | M1–M4 (Max / Ultra) | Supported | Read-Only RPM telemetry | Architecture-Supported |
| **iMac 24"** | M1 / M3 / M4 | Supported | Read-Only RPM telemetry | Architecture-Supported |

> **Honesty Note:** Only models marked **Hardware-Verified** have been directly tested on physical hardware by the maintainer. Fan speed writes are currently disabled for security until an Apple Developer ID signed `SMAppService` + XPC daemon is released.

## macOS Requirements

- **Minimum supported:** macOS 13.0 (Ventura) or newer on Apple Silicon (`arm64`), enforced via `LSMinimumSystemVersion`.
- **CI & primary test target:** GitHub Actions `macos-15` (`arm64`) + local Apple Silicon Mac mini M4.

## Cross-Checking EXIS Readings on Your Mac

Run the zero-root verification script to compare EXIS UI numbers against native macOS `sysctl` and `vm_stat` output:

```bash
./scripts/verify-telemetry.sh
```

To help upgrade your Mac model from *Architecture-Supported* to *Hardware-Verified*, open a GitHub issue with the output of `./scripts/verify-telemetry.sh` and note whether sensors and fan modes behave as expected.
