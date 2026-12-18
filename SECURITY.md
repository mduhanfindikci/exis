# Security & Hardware Safety Policy

## Local-Only Architecture
LocalAI Guard runs 100% locally on your Mac. It makes zero outbound network requests and collects no telemetry, crash reports, or analytics.

## Read-Only Default Mode
Out of the box, reading unified memory, swap, local AI ports (`127.0.0.1`), per-core temperature sensors, and fan RPM requires **zero administrator privileges**.

## Optional Fan Control Helper (`localai-fan-helper`)
- Installed only when the user explicitly authorizes manual fan control after reviewing the in-app permission sheet.
- Installed to `/Library/Application Support/LocalAI Guard/localai-fan-helper` with the parent directory locked to `root:wheel (755)`.
- Strict minimal scope: accepts only `auto <fan_index>` and `set <fan_index> <rpm>`. Contains no shell execution, file management, or network code.
- Enforces three mandatory hardware safety locks:
  1. Never allows target RPM below hardware `min_rpm`.
  2. Automatic emergency thermal override at **88°C** chip temperature.
  3. Restores macOS **Automatic** fan control whenever the application exits.
- Removable at any time via **Fan Control -> Remove Helper**.

## Disclaimer
Manual fan control and selective memory cleanup features are provided "as is" under the MIT License without warranty. Users are responsible for monitoring their hardware thermals and saving open work before closing background apps.
