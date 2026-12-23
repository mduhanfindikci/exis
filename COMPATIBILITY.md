# Hardware Compatibility & Verification Matrix

EXIS is compiled natively for **Apple Silicon (`arm64`)** macOS systems. Intel (`x86_64`) Macs are not supported.

## Support Status

| Mac Family | Apple Silicon Generations | Thermal & Memory Telemetry | Fan Control Mode | Status |
| :--- | :--- | :---: | :--- | :--- |
| **Mac mini** | M4 (16 GB) | Verified (AppleSMC + IOKit) | Read-Only by default; Optional Fan Control (`exis-fan-helper` `4750 root:staff`) | **Hardware-Verified** |
| **Mac mini** | M1 / M2 / M2 Pro / M4 Pro | Supported | Read-Only by default; Optional Fan Control | Architecture-Supported |
| **MacBook Air** | M1 / M2 / M3 / M4 | Supported | **Fanless (0 fans)** — Read-Only mode | Architecture-Supported |
| **MacBook Pro 14"/16"** | M1–M4 (Base / Pro / Max) | Supported | Read-Only by default; Optional Fan Control | Architecture-Supported |
| **Mac Studio / Mac Pro** | M1–M4 (Max / Ultra) | Supported | Read-Only by default; Optional Fan Control | Architecture-Supported |
| **iMac 24"** | M1 / M3 / M4 | Supported | Read-Only by default; Optional Fan Control | Architecture-Supported |

> **Honesty Note:** Only models marked **Hardware-Verified** have been directly tested on physical hardware by the maintainer. Fan control is opt-in (requires explicit risk consent and admin authorization); migration to a Developer ID signed `SMAppService` + XPC daemon is planned once an Apple Developer account is provisioned.

## macOS Requirements

- **Minimum supported:** macOS 13.0 (Ventura) or newer on Apple Silicon (`arm64`), enforced via `LSMinimumSystemVersion`.
- **CI & primary test target:** GitHub Actions `macos-15` (`arm64`) + local Apple Silicon Mac mini M4.

## Cross-Checking EXIS Readings on Your Mac

Run the zero-root verification script to compare EXIS UI numbers against native macOS `sysctl` and `vm_stat` output:

```bash
./scripts/verify-telemetry.sh
```

To help upgrade your Mac model from *Architecture-Supported* to *Hardware-Verified*, open a GitHub issue with the output of `./scripts/verify-telemetry.sh` and note whether sensors and fan modes behave as expected.
