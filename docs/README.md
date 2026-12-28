# EXIS Documentation Index

All project documentation organized by lifecycle status so contributors and users can immediately distinguish **active `v2.6.0` behavior** from **future RFCs** and **historical design records**.

---

## 1. Quick Links (English & Türkçe)

- **English Overview:** [`README.md`](../README.md)
- **Türkçe Genel Bakış:** [`README.tr.md`](../README.tr.md)
- **Release History:** [`CHANGELOG.md`](../CHANGELOG.md)

---

## 2. Active Documentation (`v2.6.0`)

| Document | Scope |
| :--- | :--- |
| [`docs/SPEC.md`](SPEC.md) | Current `v2.6.0` architecture, implemented data/safety contracts, and clear boundary vs. future RFCs |
| [`docs/COMPATIBILITY.md`](COMPATIBILITY.md) | Authoritative Apple Silicon hardware verification matrix (physically tested vs. unit-tested) and Activity Monitor comparison protocol |
| [`docs/DESIGN_SYSTEM.md`](DESIGN_SYSTEM.md) | Apple HIG macOS System Settings sidebar design system, 8 px grid, semantic color tokens, accessibility, and anti-slop rules |
| [`docs/ONBOARDING_SPEC.md`](ONBOARDING_SPEC.md) | 30-second zero-root read-only onboarding flow and permission hygiene contract |
| [`docs/UNINSTALL.md`](UNINSTALL.md) | Complete single-source `ExisPaths` inventory and zero-leftover removal guide |

---

## 3. Security, Privacy, Legal & Contribution

| Document | Scope |
| :--- | :--- |
| [`PRIVACY.md`](../PRIVACY.md) | Authoritative zero-telemetry policy, local data inventory, and KVKK (Law No. 6698) disclosure |
| [`TERMS.md`](../TERMS.md) | Authoritative MIT terms of use, hardware/thermal safety, and cleanup/deletion disclosures |
| [`SECURITY.md`](../SECURITY.md) | Privilege boundary, legacy `setuid` helper shutdown, strict CSP, SLSA verification, and vulnerability disclosure |
| [`CONTRIBUTING.md`](../CONTRIBUTING.md) | Contribution workflow, mandatory `./scripts/verify.sh` quality gate, and PR requirements |
| [`AGENTS.md`](../AGENTS.md) | Engineering constitution and non-negotiable static/security invariants |
| [`THIRD_PARTY_LICENSES.md`](../THIRD_PARTY_LICENSES.md) | Complete third-party crate license inventory |

---

## 4. Future Proposals / RFCs (Not Active in `v2.6.0`)

| Document | Status |
| :--- | :--- |
| [`docs/SECURITY_DAEMON_RFC.md`](SECURITY_DAEMON_RFC.md) | **Design Approved — Inactive.** Gated on Apple Developer ID provisioning (`SMAppService` LaunchDaemon + XPC with audit-token code-signing verification). Fan write control remains disabled fail-closed in `v2.6.0`. |

---

## 5. Historical Design Archive (`docs/archive/`)

Design drafts and early wireframes preserved for engineering traceability (not active product specs):

- [`docs/archive/2026-12-26-exis-zero-root-suite-design.md`](archive/2026-12-26-exis-zero-root-suite-design.md) — Implemented in `v2.6.0` (Zero-Root Flagship Suite pivot)
- [`docs/archive/WIREFRAMES.md`](archive/WIREFRAMES.md) — Early Phase 5 top-bar wireframes (superseded by the `v2.6.0` macOS System Settings sidebar)
- [`docs/archive/COMPETITOR_ANALYSIS.md`](archive/COMPETITOR_ANALYSIS.md) — Phase 5 landscape comparison notes
