# Changelog

All notable changes to EXIS are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.0.0] - 2026-12-20

### Added
- Rebranded application to **EXIS** with custom macOS squircle `.icns` icon and monochrome Retina template menu bar icon.
- **3-Stage Soft Thermal Guard** with selectable thresholds (`95°C` Soft / `90°C` Balanced / `98°C` Late), gradual `+300 RPM` ramp, `2000 RPM` equilibrium floor, and mandatory `100°C` hardware emergency lock.
- Exclusive single-choice **Auto-Switch Rule** (`Off` / `Local AI Load` / `Heavy Load`) and collapsible read-only Cockpit fan overview.
- Strict Content Security Policy (CSP) with externalized `style.css` and `app.js` assets.
- Bundle-locked `exis-fan-helper` installation verification and 8 Rust unit tests covering security allowlists and thermal state transitions.
- Official Homebrew Cask tap (`mduhanfindikci/tap/exis`) and automated `build-exis.sh` DMG packager with SHA-256 checksums.

### Changed
- Full English and Turkish localization across all 6 tabs and native macOS menus.
- Graceful adaptation for fanless Apple Silicon Macs (read-only zero-fan mode).
