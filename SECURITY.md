# Security Policy

## Supported Versions

| Version | Supported |
| :--- | :--- |
| 2.0.x (`EXIS`) | Yes |
| < 2.0 (`LocalAI Guard`) | Security fixes migrated to 2.0 |

## Security Architecture

EXIS is designed around least-privilege principles and zero external telemetry:

1. **Strict Content Security Policy (CSP):** WebView enforces `default-src 'none'`, permitting only local bundled UI assets and the Tauri IPC bridge (`ipc:`).
2. **Minimal Privileged Fan Helper (`exis-fan-helper`):**
   - Strictly optional; EXIS operates in read-only mode unless authorized.
   - Installed once to `/Library/Application Support/EXIS/exis-fan-helper` (`root:wheel`, `755` dir, `4755` binary).
   - Zero networking, zero file I/O, zero shell execution — accepts only `auto <fan_idx>` and `set <fan_idx> <rpm>`.
   - Installation verifies the helper is a regular file (not a symlink) inside the running app bundle.
3. **Input Allowlisting & Bounds Enforcement:** All Ollama environment variables and closable GUI apps are validated against strict fixed allowlists; configuration bounds are clamped on load and save.
4. **Hardware Thermal Safety Guarantees:** Hardware minimum RPM floor, mandatory **100°C** hard emergency cooling with hysteresis, and automatic restore to **macOS Automatic** on exit or helper removal.
5. **100% Local Operation:** Zero telemetry, crash reports, or analytics. Probes are restricted to `127.0.0.1`.

## Reporting a Vulnerability

Please use GitHub's **Private Vulnerability Reporting** (Security Advisories) rather than opening a public issue.

## Disclaimer

Provided under the MIT License **"AS IS", without warranty of any kind**. Modifying hardware fan speeds via AppleSMC is optional and at the user's discretion.
