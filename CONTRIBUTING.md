# Contributing to EXIS

Thank you for helping improve EXIS.

## Development Setup

Prerequisites: Apple Silicon Mac, Xcode Command Line Tools, Rust (`rustup`), and Tauri CLI v2 (`cargo install tauri-cli --version "^2" --locked`).

```bash
git clone https://github.com/mduhanfindikci/exis.git
cd exis/app
cargo tauri dev
```

## Quality Gates (Required Before PR)

Run the full test and lint suite before opening a Pull Request:

```bash
cd app/src-tauri
cargo test
cargo clippy --all-targets -- -D warnings
```

## Security Principles

- Never relax the strict CSP in `app/src-tauri/tauri.conf.json`.
- Never add external network calls or telemetry; local probes must remain strictly bound to `127.0.0.1`.
- Never weaken hardware thermal limits (minimum SMC RPM floor, 100°C emergency lock, or automatic restore on quit).
