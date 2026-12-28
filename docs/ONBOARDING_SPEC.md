# EXIS 30-Second Onboarding & Permission Hygiene (`docs/ONBOARDING_SPEC.md`)

## 1. Core Principle: Zero Friction, Zero Fear, Immediate Value

First launch MUST NOT ask for:
- Accounts, emails, telemetry opt-ins, or newsletters.
- Multi-step marketing carousels or decorative animations.
- `sudo` / administrator passwords or Full Disk Access on startup.

Onboarding runs **100% read-only** and delivers concrete truth about the user's own Mac inside 10 seconds.

---

## 2. Exact 30-Second Timeline

### Phase 1: `0–3s` — Quiet Read-Only Discovery
- Single calm progress line (`Scanning unified memory, Metal GPU budget, local AI paths, and security state...`).
- Strictly read-only checks:
  1. Real RAM (`host_statistics64`: Used, Free, Total, Swap, Pressure)
  2. Metal GPU AI budget (`MTLDevice.recommendedMaxWorkingSetSize`)
  3. Runtime thermal sensors & fan presence (safe on fanless MacBook Air)
  4. Local model roots (`~/.ollama/models`, `~/.lmstudio/models`, `~/.cache/huggingface/hub`) and loopback `127.0.0.1` AI engine probes
  5. Legacy setuid fan helper audit at `/Library/Application Support/EXIS/exis-fan-helper`

### Phase 2: `3–10s` — Hardware Mirror
Display a concise, factual summary of the user's actual machine:
- Example: `16 GB Unified Memory · GPU AI Budget: ~12.0 GB · Real Free: 6.4 GB`
- Concrete class guidance computed from real budget: `Recommended class: 7B–8B (Q4) Comfortable · 14B (Q4) Tight`
- Trust line: `100% offline — localhost only. Zero data leaves this Mac.`

### Phase 3: `10–20s` — Single Highest-Value Real Finding (3 Scenarios)

Exactly **one** finding card is highlighted based on strict priority:

1. **Scenario A — Legacy `4750`/`4755` Setuid Fan Helper Detected (Priority #1 — Security):**
   - Clear security alert showing the exact path, owner (`uid:gid`), octal permissions, and symlink check.
   - Primary CTA: **"Remove Safely Now"** (opens explicit confirmation dialog; only asks for macOS admin password if the user confirms removal) + secondary **"Restore Automatic"**.
2. **Scenario B — Local AI Models Found (Priority #2):**
   - Factual summary: `Found N models taking X GB across Ollama / LM Studio` (plus active loaded-model or swap alert if detected).
   - Primary CTA: **"Inspect Model Map & Speed Advice"**.
3. **Scenario C — Clean Mac / No Local AI Engines Yet (Priority #3):**
   - Calm guidance tailored to their real GPU budget: `No local AI runtime detected yet. With your ~Y GB GPU budget, 8B–14B (Q4) models are a comfortable starting point.`
   - Primary CTA: **"Get Started"** (`Başla`) or **"Cleanup →"** (`Temizlik →`).

### Phase 4: `20–30s` — Clean Exit into Overview
- Always show one clear primary action button + one quiet skip button.
- Onboarding is shown once on first launch (can be re-opened from **System → Hardware Summary**) and persists completion locally in `~/.config/exis/config.json`.

---

## 3. Permission Hygiene Contract

| Permission | Requested at Launch? | When Requested |
| :--- | :---: | :--- |
| Administrator / `osascript` | **Never** | Only when user explicitly confirms **Remove Legacy Helper** (or future notarized `SMAppService` approval) |
| Full Disk Access | **Never** | Not required; EXIS only reads user-owned home model paths and public macOS telemetry APIs |
| Automation (`Apple Events`) | **Never** | Only when user explicitly checks apps and confirms **Clean Memory** |
| Network (Internet) | **Never** | Loopback `127.0.0.1` / `localhost` only |
