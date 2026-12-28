# EXIS Design System (`docs/DESIGN_SYSTEM.md`)

EXIS follows **Apple Human Interface Guidelines (macOS)** strictly. Every screen should feel indistinguishable in restraint, clarity, and trustworthiness from macOS **System Settings** and **Activity Monitor**.

---

## 1. Anti-Slop Prohibitions (Hard Rules)

The following visual anti-patterns are strictly forbidden across all views and components:
- Neon purple/cyan/blue gradients, mesh backgrounds, or glowing borders/cards.
- Gratuitous animations, pulsing badges, spinning decorative graphics, or spring-bounce clutter.
- Emoji clutter in tab titles, section headings, metric cards, or action buttons.
- Cramped card grids, nested cards-inside-cards, heavy drop shadows, or rainbow color palettes.
- Fake numbers (`0 °C`, `0 RPM`), placeholder `"Coming soon"` rows, or unclickable/dead buttons.

---

## 2. Typography

- **UI Font:** `-apple-system, BlinkMacSystemFont, "SF Pro Text", "SF Pro Display", sans-serif`
- **Monospace (paths, hashes, commands, logs):** `ui-monospace, "SF Mono", Menlo, monospace`
- **Numeric Stability:** ALL live metrics (RAM, GB, %, tok/s, TTFT, °C, RPM, disk bytes) MUST use `font-variant-numeric: tabular-nums` so numbers never jitter horizontally on refresh.
- **Scale:**
  - Hero metric: `28px` / weight `600` / tight tracking (`-0.02em`)
  - Section title: `13px` / weight `600`
  - Body / table row: `12px` / weight `400` / line-height `1.45`
  - Secondary metadata / caption: `11px` / muted token

---

## 3. Strict 8 px Spatial Grid

- All spacing, padding, and gaps MUST be multiples of `8px` (`8px`, `16px`, `24px`; micro icon/label gaps `4px` only where optically required).
- Generous negative space over dense clutter: prefer scannable macOS inset grouped tables and calm two-column splits over multi-card mosaics.
- Border radii: `10px` panels/cards, `8px` banners/modals, `6px` buttons/inputs, `999px` status pills.
- Separators: crisp `1px` hairline dividers (`var(--hairline)`), never thick heavy borders.

---

## 4. Semantic Color & Surface Tokens (Light & Dark Mode)

Colors exist solely for hierarchy and real semantic state — never decoration:

| Token | Light Mode (macOS Native) | Dark Mode (macOS Native) | Usage |
| :--- | :--- | :--- | :--- |
| `--surface-window` | `#ececec` | `#1e1e1e` | Main window canvas |
| `--surface-sidebar` | `#f5f5f7` | `#262628` | Toolbar / navigation bar |
| `--surface-panel` | `#ffffff` | `#252527` | Inset grouped panel / card |
| `--surface-control` | `#ffffff` | `#323234` | Inputs, buttons, selects |
| `--hairline` | `rgba(0, 0, 0, 0.10)` | `rgba(255, 255, 255, 0.10)` | 1 px panel/row divider |
| `--text-primary` | `#1d1d1f` | `#f5f5f7` | Primary labels & metrics |
| `--text-secondary` | `#6e6e73` | `#98989d` | Captions, units, paths |
| `--accent` | `#007aff` | `#0a84ff` | Single primary action / focus ring |
| `--status-ok` | `#248a3d` | `#30d158` | Comfortable / Healthy |
| `--status-warn` | `#b25000` | `#ffd60a` | Tight / Attention / Thermal rise |
| `--status-crit` | `#d70015` | `#ff453a` | Does Not Fit / Critical Security Alert |

---

## 5. Information Hierarchy (3-Second Rule)

### Native macOS System Settings Sidebar Order (6 Sections)
- **Workspace (`Çalışma Alanı`):**
  1. **Overview** (`Genel Bakış`)
  2. **Models** (`Modeller`)
  3. **Cleanup** (`Temizlik`)
  4. **AI Tuning** (`Yapay Zeka`)
- **Management (`Yönetim`):**
  5. **System** (`Sistem`)
  6. **Diagnostics** (`Tanı`)

Each section opens with a calm Page Header (title + single-line subtitle + primary action) and keeps normal daily use uncluttered at the top while folding advanced/extra tools into downward-opening accordions (`<details class="acc-group">`).

### Overview Reading Order (Within 3 Seconds)
When Overview opens, the user's eye MUST read in strict order:
1. **3-Card Hero Strip:** **Memory** (real Used / Free / Swap / Metal GPU budget + 60s sparkline) · **Thermal** (CPU °C + 60s sparkline + GPU + MacBook Battery if present) · **Storage** (free SSD + Cleanup shortcut)
2. **Active Models & Top Memory Consumers:** Loaded local AI models + top 5 memory apps
3. **Folded Hardware Details:** Categorized temperature sensors (`CPU`, `GPU`, `System`, `SSD`) collapsed cleanly by default
4. **Top Security Banner (Conditional):** Displayed automatically if a legacy pre-v2.5 setuid helper is detected on disk

---

## 6. Mandatory 3 Component States

Every screen, table, and async panel MUST implement all three states cleanly:
1. **Loading:** Calm skeleton or single-line progress indicator with cancel support for long operations (benchmarks, scans).
2. **Empty:** Plain explanation of *why* it is empty + one concrete next step (never a blank box).
3. **Error:** Exact, non-jargon technical reason + concrete recovery button (e.g., *Retry*, *Restore Automatic*, *Undo Change*).

---

## 7. Accessibility & Localization

- **Keyboard:** Full Tab navigation, visible `:focus-visible` focus rings (`2px solid var(--accent)`), Escape closes modals and restores previous focus, macOS shortcuts (`⌘1–6`, `⌘R`, `⌘,`, `⌘W`).
- **VoiceOver / ARIA:** Semantic landmarks (`main`, `nav`, `role="tablist"`, `role="tab"`, `role="tabpanel"`, `role="dialog"`, `aria-modal="true"`, `role="alert"` / `aria-live="polite"`). Every icon-only control carries `aria-label`.
- **Motion:** Respect `@media (prefers-reduced-motion: reduce)` unconditionally.
- **Localization:** Complete, natural **Turkish (`tr`)** and **English (`en`)** dictionaries. Zero hardcoded UI copy inside Rust/HTML logic; system language auto-detected on first launch.
