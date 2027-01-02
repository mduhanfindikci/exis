use crate::i18n::{tr, Lang};
use crate::model::{LoadState, OnboardingScenario, TabId, UiRenderInput, UiSnapshotSummary};
use exis_bench::compare_benchmarks;
use exis_core::{
    build_sparkline_points, compute_kv_comparison_matrix, FitStatus, KvCachePrecision, Metric,
};
use exis_providers::ModelState;
use std::fmt::Write as _;

pub fn esc_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn fmt_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        format!("{:.2} GB", b / GIB)
    } else if b >= MIB {
        format!("{:.0} MB", b / MIB)
    } else if b >= KIB {
        format!("{:.0} KB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

pub fn fmt_temp_metric(m: &Metric<f64>, fahrenheit: bool, precise: bool, lang: Lang) -> String {
    match m {
        Metric::Value(c) if c.is_finite() => {
            let val = if fahrenheit { c * 9.0 / 5.0 + 32.0 } else { *c };
            let unit = if fahrenheit { "°F" } else { "°C" };
            if precise {
                format!("{val:.1} {unit}")
            } else {
                format!("{} {unit}", val.round() as i64)
            }
        }
        Metric::Unsupported => tr(lang, "metric_unsupported").to_string(),
        _ => tr(lang, "metric_unavailable").to_string(),
    }
}

pub fn fmt_metric_f64(m: &Metric<f64>, suffix: &str, decimals: usize, lang: Lang) -> String {
    match m {
        Metric::Value(v) if v.is_finite() => format!("{v:.decimals$}{suffix}"),
        Metric::Unsupported => tr(lang, "metric_unsupported").to_string(),
        _ => tr(lang, "metric_unavailable").to_string(),
    }
}

pub fn fmt_metric_u64(m: &Metric<u64>, suffix: &str, lang: Lang) -> String {
    match m {
        Metric::Value(v) => format!("{v}{suffix}"),
        Metric::Unsupported => tr(lang, "metric_unsupported").to_string(),
        Metric::Unavailable(_) => tr(lang, "metric_unavailable").to_string(),
    }
}

fn render_sparkline_svg(samples: &[f64], min_v: f64, max_v: f64, line_cls: &str) -> String {
    if samples.len() < 2 {
        return String::new();
    }
    let pts = build_sparkline_points(samples, 120.0, 28.0, min_v, max_v);
    if pts.is_empty() {
        return String::new();
    }
    format!(
        "<svg class=\"sparkline\" viewBox=\"0 0 120 28\" preserveAspectRatio=\"none\" aria-hidden=\"true\"><polyline class=\"{line_cls}\" points=\"{pts}\" /></svg>"
    )
}

fn display_keep_alive(val: &str, lang: Lang) -> String {
    match (lang, val) {
        (Lang::Tr, "0") => "hemen kapat".into(),
        (Lang::En, "0") => "unload now".into(),
        (Lang::Tr, "5m") => "5 dk".into(),
        (Lang::Tr, "15m") => "15 dk".into(),
        (Lang::Tr, "30m") => "30 dk".into(),
        _ => val.to_string(),
    }
}

fn display_mem_pressure(raw: &str, lang: Lang) -> String {
    match (lang, raw.trim()) {
        (Lang::En, "Uyarı" | "Warning") => "Warning".into(),
        (Lang::En, "Kritik" | "Critical") => "Critical".into(),
        (Lang::En, "Bilinmiyor" | "Unknown") => "Unknown".into(),
        (Lang::En, "Normal") => "Normal".into(),
        (Lang::Tr, "Warning" | "Uyarı") => "Uyarı".into(),
        (Lang::Tr, "Critical" | "Kritik") => "Kritik".into(),
        (Lang::Tr, "Unknown" | "Bilinmiyor") => "Bilinmiyor".into(),
        (Lang::Tr, "Normal") => "Normal".into(),
        _ => raw.to_string(),
    }
}

fn display_launch_program(program: &str, lang: Lang) -> String {
    let trimmed = program.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("(belirtilmemiş)")
        || trimmed.eq_ignore_ascii_case("belirtilmemiş")
        || trimmed.eq_ignore_ascii_case("(not specified)")
        || trimmed.eq_ignore_ascii_case("not specified")
    {
        if lang == Lang::Tr {
            "Belirtilmemiş".into()
        } else {
            "Not specified".into()
        }
    } else {
        trimmed.to_string()
    }
}

fn display_sensor_category(cat: &str, lang: Lang) -> String {
    match (lang, cat) {
        (Lang::Tr, "CPU") => "İşlemci (CPU)".into(),
        (Lang::En, "CPU") => "Processor (CPU)".into(),
        (Lang::Tr, "GPU") => "Grafik (GPU)".into(),
        (Lang::En, "GPU") => "Graphics (GPU)".into(),
        (Lang::Tr, "Sistem") => "Sistem ve Güç".into(),
        (Lang::En, "Sistem") => "System & Power".into(),
        (Lang::Tr, "Disk Sürücüleri") => "Depolama (SSD)".into(),
        (Lang::En, "Disk Sürücüleri") => "Storage (SSD)".into(),
        _ => cat.to_string(),
    }
}

fn display_sensor_name(name: &str, lang: Lang) -> String {
    if lang == Lang::En {
        return name.to_string();
    }
    if name == "CPU Core Average" {
        return "İşlemci Ortalaması".into();
    }
    if name == "CPU Die Peak" {
        return "İşlemci En Yüksek".into();
    }
    if let Some(rest) = name.strip_prefix("Performance Core ") {
        return format!("Performans Çekirdeği {rest}");
    }
    if let Some(rest) = name.strip_prefix("Efficiency Core ") {
        return format!("Verimlilik Çekirdeği {rest}");
    }
    if name == "GPU Cluster Average" {
        return "Grafik Ortalaması".into();
    }
    if let Some(rest) = name.strip_prefix("GPU Core ") {
        return format!("Grafik Çekirdeği {rest}");
    }
    if name == "SoC / Unified Memory" {
        return "Bellek ve Yonga (SoC)".into();
    }
    if name == "Power Delivery / PMU" {
        return "Güç Yönetimi".into();
    }
    if name == "NAND / SSD" {
        return "SSD Depolama".into();
    }
    if name == "Battery / Chassis" {
        return "Pil ve Kasa".into();
    }
    name.to_string()
}

fn render_sidebar_button(
    out: &mut String,
    tab: TabId,
    idx: usize,
    active_tab: TabId,
    meta: Option<&str>,
    lang: Lang,
) {
    let active = tab == active_tab;
    let cls = if active { "nav-btn active" } else { "nav-btn" };
    let sel = if active { "true" } else { "false" };
    let meta_html = meta
        .filter(|m| !m.is_empty())
        .map(|m| format!("<span class=\"nav-meta tabular\">{}</span>", esc_html(m)))
        .unwrap_or_default();
    let _ = write!(
        out,
        "<button type=\"button\" class=\"{cls}\" role=\"tab\" aria-selected=\"{sel}\" aria-controls=\"pane-{k}\" data-action=\"open-tab\" data-arg=\"{k}\" title=\"⌘{n}\"><span>{lbl}</span>{meta_html}</button>",
        k = tab.key(),
        n = idx + 1,
        lbl = esc_html(tr(lang, tab.i18n_key())),
    );
}

/// Renders the native macOS System Settings sidebar + detail interface (strict CSP: zero inline `on*=` or `style=`).
pub fn render_app(input: &UiRenderInput) -> String {
    if input.show_onboarding {
        return render_onboarding(input);
    }

    let lang = input.lang;
    let mut out = String::with_capacity(14_336);

    let chip_sub = input
        .snapshot
        .as_ref()
        .map(|s| {
            let ram_gb = s
                .memory
                .value()
                .map(|m| ((m.total_bytes as f64) / 1_073_741_824.0).round() as u64)
                .unwrap_or(0);
            if ram_gb > 0 {
                format!("{} · {} GB", s.chip_name, ram_gb)
            } else {
                s.chip_name.clone()
            }
        })
        .unwrap_or_else(|| "Apple Silicon".into());

    let models_count_str = input
        .inventory
        .as_ref()
        .filter(|inv| !inv.models.is_empty())
        .map(|inv| inv.models.len().to_string());
    let backups_count_str = if !input.journal.is_empty() {
        Some(input.journal.len().to_string())
    } else {
        None
    };

    out.push_str("<div class=\"workspace-shell\">");

    // Left macOS System Settings Sidebar
    let _ = write!(
        out,
        "<aside class=\"sidebar\"><div class=\"sidebar-head\"><div class=\"brand-title\">EXIS</div><div class=\"chip-sub tabular\">{}</div></div><nav class=\"sidebar-nav\" role=\"tablist\" aria-label=\"EXIS\"><div class=\"sidebar-group-lbl\">{}</div>",
        esc_html(&chip_sub),
        esc_html(tr(lang, "sb_workspace")),
    );
    render_sidebar_button(&mut out, TabId::Cockpit, 0, input.active_tab, None, lang);
    render_sidebar_button(
        &mut out,
        TabId::Models,
        1,
        input.active_tab,
        models_count_str.as_deref(),
        lang,
    );
    render_sidebar_button(&mut out, TabId::Storage, 2, input.active_tab, None, lang);
    render_sidebar_button(&mut out, TabId::Tuning, 3, input.active_tab, None, lang);

    let _ = write!(
        out,
        "<div class=\"sidebar-group-lbl mt-16\">{}</div>",
        esc_html(tr(lang, "sb_manage"))
    );
    render_sidebar_button(
        &mut out,
        TabId::System,
        4,
        input.active_tab,
        backups_count_str.as_deref(),
        lang,
    );
    render_sidebar_button(&mut out, TabId::Debug, 5, input.active_tab, None, lang);

    let _ = write!(
        out,
        "</nav><div class=\"sidebar-foot\"><div class=\"muted tabular\"><span class=\"live-dot\" aria-hidden=\"true\"></span>{}</div><button type=\"button\" class=\"btn btn-sm\" data-action=\"hide-window\" title=\"⌘W\">{}</button></div></aside>",
        esc_html(tr(lang, "footer_live")),
        esc_html(tr(lang, "btn_hide")),
    );

    // Right Main Content Column
    out.push_str("<div class=\"main-column\">");

    if let Some(snap) = input.snapshot.as_ref() {
        if snap.legacy_helper.present {
            render_legacy_alert_banner(&mut out, snap, lang);
        }
    }

    if let Some(ref msg) = input.status_message {
        let _ = write!(
            out,
            "<div class=\"status-toast\" role=\"status\" aria-live=\"polite\">{}</div>",
            esc_html(msg)
        );
    }

    let _ = write!(
        out,
        "<main class=\"content\"><section id=\"pane-{}\" class=\"pane\" role=\"tabpanel\">",
        input.active_tab.key()
    );
    match &input.load_state {
        LoadState::Loading => {
            let _ = write!(
                out,
                "<div class=\"state-card\" role=\"status\" aria-live=\"polite\"><div class=\"skeleton-line\"></div><p class=\"muted\">{}</p></div>",
                esc_html(tr(lang, "state_loading"))
            );
        }
        LoadState::Error(err) => {
            let _ = write!(
                out,
                "<div class=\"state-card state-error\" role=\"alert\"><h2>{}</h2><p class=\"muted\">{}</p><button type=\"button\" class=\"btn primary\" data-action=\"refresh\">{}</button></div>",
                esc_html(tr(lang, "state_error_title")),
                esc_html(err),
                esc_html(tr(lang, "btn_retry"))
            );
        }
        _ => match input.active_tab {
            TabId::Cockpit => render_cockpit(&mut out, input),
            TabId::Models => render_models(&mut out, input),
            TabId::Storage => render_storage(&mut out, input),
            TabId::Tuning => render_tuning(&mut out, input),
            TabId::System => render_system(&mut out, input),
            TabId::Debug => render_debug(&mut out, input),
        },
    }
    out.push_str("</section></main></div></div>");

    out
}

pub fn render_onboarding(input: &UiRenderInput) -> String {
    let lang = input.lang;
    let mut out = String::with_capacity(4096);

    let _ = write!(
        out,
        "<div class=\"onboarding\"><header class=\"ob-header\"><div><h1>{}</h1><p class=\"muted\">{}</p></div><div class=\"row-actions\"><button type=\"button\" class=\"btn btn-sm\" data-action=\"toggle-lang\">{}</button><button type=\"button\" class=\"btn btn-sm\" data-action=\"finish-onboarding\" data-arg=\"cockpit\">{}</button></div></header>",
        esc_html(tr(lang, "ob_title")),
        esc_html(tr(lang, "ob_subtitle")),
        if lang == Lang::Tr { "EN" } else { "TR" },
        esc_html(tr(lang, "ob_skip")),
    );

    match &input.load_state {
        LoadState::Loading => {
            let _ = write!(
                out,
                "<section class=\"card\" role=\"status\" aria-live=\"polite\"><div class=\"skeleton-line\"></div><p class=\"muted\">{}</p></section>",
                esc_html(tr(lang, "ob_scanning"))
            );
        }
        LoadState::Error(err) => {
            let _ = write!(
                out,
                "<section class=\"card state-error\" role=\"alert\"><h2>{}</h2><p class=\"muted\">{}</p><button type=\"button\" class=\"btn primary\" data-action=\"refresh\">{}</button></section>",
                esc_html(tr(lang, "state_error_title")),
                esc_html(err),
                esc_html(tr(lang, "btn_retry"))
            );
        }
        _ => {
            if let Some(snap) = input.snapshot.as_ref() {
                let total_ram = snap
                    .memory
                    .value()
                    .map(|m| fmt_bytes(m.total_bytes))
                    .unwrap_or_else(|| tr(lang, "metric_unavailable").into());
                let free_ram = snap
                    .memory
                    .value()
                    .map(|m| fmt_bytes(m.available_bytes))
                    .unwrap_or_else(|| tr(lang, "metric_unavailable").into());
                let gpu_budget = snap
                    .gpu_budget_bytes
                    .copied_value()
                    .map(fmt_bytes)
                    .unwrap_or_else(|| tr(lang, "metric_unavailable").into());
                let class_hint =
                    hardware_class_hint(snap.gpu_budget_bytes.copied_value().unwrap_or(0), lang);

                let _ = write!(
                    out,
                    "<section class=\"card\"><div class=\"card-title\"><span>{}</span><span class=\"badge b-ok\">{}</span></div><div class=\"kpi-grid\"><div class=\"kpi\"><span class=\"muted\">{}</span><strong class=\"tabular\">{}</strong></div><div class=\"kpi\"><span class=\"muted\">{}</span><strong class=\"tabular\">{}</strong></div><div class=\"kpi\"><span class=\"muted\">{}</span><strong class=\"tabular\">{}</strong></div></div><p class=\"muted\">{}</p></section>",
                    esc_html(tr(lang, "ob_hw_mirror")),
                    esc_html(tr(lang, "ob_offline_badge")),
                    esc_html(&snap.chip_name),
                    esc_html(&total_ram),
                    esc_html(tr(lang, "ob_gpu_budget")),
                    esc_html(&gpu_budget),
                    esc_html(tr(lang, "ob_real_free")),
                    esc_html(&free_ram),
                    esc_html(&class_hint),
                );
            }

            out.push_str("<section class=\"card\">");
            let _ = write!(
                out,
                "<div class=\"card-title\"><span>{}</span></div>",
                esc_html(tr(lang, "ob_finding_title"))
            );
            match input.onboarding_scenario() {
                OnboardingScenario::LegacyHelperFound => {
                    let path = input
                        .snapshot
                        .as_ref()
                        .map(|s| s.legacy_helper.path.as_str())
                        .unwrap_or("");
                    let _ = write!(
                        out,
                        "<div class=\"finding finding-crit\" role=\"alert\"><strong>{}</strong><p class=\"muted\"><code class=\"path\">{}</code></p><div class=\"row-actions\"><button type=\"button\" class=\"btn danger\" data-action=\"open-remove-helper-modal\">{}</button><button type=\"button\" class=\"btn\" data-action=\"restore-legacy-auto\">{}</button></div></div>",
                        esc_html(tr(lang, "ob_sec_alert")),
                        esc_html(path),
                        esc_html(tr(lang, "ob_sec_cta")),
                        esc_html(tr(lang, "btn_restore_auto")),
                    );
                }
                OnboardingScenario::ModelsFound => {
                    let (count, bytes) = input
                        .inventory
                        .as_ref()
                        .map(|inv| (inv.models.len(), inv.unique_disk_bytes))
                        .unwrap_or((0, 0));
                    let summary = if lang == Lang::Tr {
                        format!(
                            "Bu Mac'te toplam {} yer kaplayan {} yerel model bulundu.",
                            fmt_bytes(bytes),
                            count
                        )
                    } else {
                        format!(
                            "Found {} local AI model(s) using {} net disk space.",
                            count,
                            fmt_bytes(bytes)
                        )
                    };
                    let _ = write!(
                        out,
                        "<div class=\"finding\"><p class=\"tabular\">{}</p><button type=\"button\" class=\"btn primary\" data-action=\"finish-onboarding\" data-arg=\"models\">{}</button></div>",
                        esc_html(&summary),
                        esc_html(tr(lang, "ob_models_cta")),
                    );
                }
                OnboardingScenario::CleanMac => {
                    let _ = write!(
                        out,
                        "<div class=\"finding\"><strong>{}</strong><p class=\"muted\">{}</p><div class=\"row-actions\"><button type=\"button\" class=\"btn primary\" data-action=\"finish-onboarding\" data-arg=\"cockpit\">{}</button><button type=\"button\" class=\"btn\" data-action=\"finish-onboarding\" data-arg=\"storage\">{}</button></div></div>",
                        esc_html(tr(lang, "ob_clean_title")),
                        esc_html(tr(lang, "ob_clean_desc")),
                        esc_html(tr(lang, "ob_open_cockpit")),
                        esc_html(tr(lang, "btn_open_storage")),
                    );
                }
            }
            out.push_str("</section>");
        }
    }

    let _ = write!(
        out,
        "<div class=\"ob-footer\"><button type=\"button\" class=\"btn primary\" data-action=\"finish-onboarding\" data-arg=\"cockpit\">{}</button></div></div>",
        esc_html(tr(lang, "ob_open_cockpit")),
    );
    out
}

fn hardware_class_hint(gpu_budget_bytes: u64, lang: Lang) -> String {
    let gb = gpu_budget_bytes as f64 / 1_073_741_824.0;
    if gb >= 22.0 {
        if lang == Lang::Tr {
            "Önerilen model boyutu: 14B modeller rahat, 32B modeller dengeli çalışır.".into()
        } else {
            "Recommended size: 14B models run comfortably; 32B models fit with q8_0 KV.".into()
        }
    } else if gb >= 10.0 {
        if lang == Lang::Tr {
            "Önerilen model boyutu: 7B–8B modeller rahat, 14B modeller sıkıştırma ile çalışır."
                .into()
        } else {
            "Recommended size: 7B–8B models run comfortably; 14B fits tightly with q8_0 KV.".into()
        }
    } else if lang == Lang::Tr {
        "Önerilen model boyutu: 3B–4B modeller rahat, 7B modeller sınırda çalışır.".into()
    } else {
        "Recommended size: 3B–4B models run comfortably; 7B fits tightly.".into()
    }
}

fn render_legacy_alert_banner(out: &mut String, snap: &UiSnapshotSummary, lang: Lang) {
    let audit = &snap.legacy_helper;
    let mode = audit.mode_octal.as_deref().unwrap_or("?");
    let disabled = if audit.can_restore_auto {
        ""
    } else {
        " disabled"
    };
    let perm_lbl = if lang == Lang::Tr { "izin" } else { "perm" };
    let _ = write!(
        out,
        "<div class=\"banner banner-crit\" role=\"alert\"><div><strong>{}</strong><div class=\"muted tabular\"><code class=\"path\">{}</code> · {perm_lbl} {}</div></div><div class=\"row-actions\"><button type=\"button\" class=\"btn btn-sm\" data-action=\"restore-legacy-auto\"{disabled}>{}</button><button type=\"button\" class=\"btn btn-sm danger\" data-action=\"open-remove-helper-modal\">{}</button></div></div>",
        esc_html(tr(lang, "legacy_title")),
        esc_html(&audit.path),
        esc_html(mode),
        esc_html(tr(lang, "btn_restore_auto")),
        esc_html(tr(lang, "btn_remove_helper")),
    );
}

fn render_cockpit(out: &mut String, input: &UiRenderInput) {
    let lang = input.lang;
    let Some(snap) = input.snapshot.as_ref() else {
        let _ = write!(
            out,
            "<div class=\"state-card\"><p class=\"muted\">{}</p><button type=\"button\" class=\"btn\" data-action=\"refresh\">{}</button></div>",
            esc_html(tr(lang, "state_loading")),
            esc_html(tr(lang, "btn_refresh"))
        );
        return;
    };

    // Page Header
    let _ = write!(
        out,
        "<header class=\"page-header\"><div><h1 class=\"page-title\">{}</h1><p class=\"page-sub\">{}</p></div><div class=\"row-actions\"><button type=\"button\" class=\"btn btn-sm primary\" data-action=\"open-clean-modal\">{}</button></div></header>",
        esc_html(tr(lang, "tab_cockpit")),
        esc_html(tr(lang, "sub_cockpit")),
        esc_html(tr(lang, "btn_clean_mem")),
    );

    // 3-Card Hero KPI Strip (Memory | Thermal & Battery | Storage)
    let (ram_pct, ram_free, swap_str) = match &snap.memory {
        Metric::Value(m) => (
            format!("{:.1}%", m.used_pct),
            fmt_bytes(m.available_bytes),
            fmt_bytes(m.swap_used_bytes),
        ),
        _ => {
            let na = tr(lang, "metric_unavailable").to_string();
            (na.clone(), na.clone(), na)
        }
    };
    let gpu_budget = snap
        .gpu_budget_bytes
        .copied_value()
        .map(fmt_bytes)
        .unwrap_or_else(|| tr(lang, "metric_unavailable").into());
    let pressure_cls = match snap.mem_pressure.as_str() {
        "Kritik" | "Critical" => "badge b-crit",
        "Uyarı" | "Warning" => "badge b-warn",
        "Normal" => "badge b-ok",
        _ => "badge b-norm",
    };
    let ram_svg = render_sparkline_svg(&snap.history.ram_pct, 0.0, 100.0, "spark-line");

    let cpu_t = fmt_temp_metric(
        &snap.cpu_temp_c,
        input.prefs.temp_unit_f,
        input.prefs.temp_precise,
        lang,
    );
    let gpu_t = fmt_temp_metric(
        &snap.gpu_temp_c,
        input.prefs.temp_unit_f,
        input.prefs.temp_precise,
        lang,
    );
    let gpu_util = fmt_metric_f64(&snap.gpu_utilization_pct, "%", 0, lang);
    let temp_svg = render_sparkline_svg(&snap.history.cpu_temp_c, 25.0, 100.0, "spark-line-warm");
    let battery_line = match &snap.battery {
        Metric::Value(b) => {
            let chg = if b.is_charging {
                if lang == Lang::Tr {
                    " · Şarjda"
                } else {
                    " · Charging"
                }
            } else {
                ""
            };
            format!(
                "<div class=\"muted tabular mt-8\">{}: {:.1}% · {} {} · {}%{}</div>",
                if lang == Lang::Tr { "Pil" } else { "Battery" },
                b.max_capacity_pct,
                b.cycle_count,
                if lang == Lang::Tr {
                    "döngü"
                } else {
                    "cycles"
                },
                b.current_charge_pct,
                chg
            )
        }
        _ => String::new(),
    };

    let pressure_lbl = display_mem_pressure(&snap.mem_pressure, lang);
    out.push_str("<div class=\"kpi-strip\">");
    let _ = write!(
        out,
        "<article class=\"card card-compact\"><div class=\"kpi-head\"><span>{}</span><span class=\"{pressure_cls}\">{}</span></div><div class=\"kpi-row-inline\"><div class=\"kpi-hero tabular\">{}</div>{ram_svg}</div><div class=\"muted tabular\">{}: {} · {}: {}</div><div class=\"muted tabular\">{}: {}</div></article>",
        esc_html(tr(lang, "ck_memory")),
        esc_html(&pressure_lbl),
        esc_html(&ram_pct),
        esc_html(tr(lang, "ck_free")),
        esc_html(&ram_free),
        esc_html(tr(lang, "ck_swap")),
        esc_html(&swap_str),
        esc_html(tr(lang, "ob_gpu_budget")),
        esc_html(&gpu_budget),
    );
    let _ = write!(
        out,
        "<article class=\"card card-compact\"><div class=\"kpi-head\"><span>{}</span><span class=\"badge b-norm\">CPU</span></div><div class=\"kpi-row-inline\"><div class=\"kpi-hero tabular\">{}</div>{temp_svg}</div><div class=\"muted tabular\">GPU: {} · {}</div>{battery_line}</article>",
        esc_html(tr(lang, "ck_hw_health")),
        esc_html(&cpu_t),
        esc_html(&gpu_t),
        esc_html(&gpu_util),
    );
    let cache_line = input
        .storage
        .as_ref()
        .map(|st| {
            format!(
                "{}: {}",
                if lang == Lang::Tr {
                    "Önbellek"
                } else {
                    "Caches"
                },
                fmt_bytes(st.total_cache_bytes)
            )
        })
        .unwrap_or_else(|| {
            format!(
                "{}: {}",
                if lang == Lang::Tr { "Toplam" } else { "Total" },
                fmt_bytes(snap.ssd_total_bytes)
            )
        });
    let _ = write!(
        out,
        "<article class=\"card card-compact card-flex\"><div class=\"kpi-head\"><span>{}</span><button type=\"button\" class=\"btn btn-sm\" data-action=\"open-tab\" data-arg=\"storage\">{}</button></div><div class=\"kpi-hero tabular\">{}</div><div class=\"muted tabular\">{}</div><div class=\"muted tabular\">{}</div></article>",
        esc_html(tr(lang, "ck_storage_savings")),
        esc_html(tr(lang, "btn_open_storage")),
        esc_html(&fmt_bytes(snap.ssd_avail_bytes)),
        esc_html(tr(lang, "ck_ssd_free")),
        esc_html(&cache_line),
    );
    out.push_str("</div>");

    // Row 2: Active AI Models | Top Memory Consumers
    out.push_str("<div class=\"grid-2 mt-16\">");

    let active_badge = if snap.loaded_models.is_empty() {
        format!(
            "<span class=\"badge b-norm\">{}</span>",
            if lang == Lang::Tr { "Boşta" } else { "Idle" }
        )
    } else {
        format!(
            "<span class=\"badge b-ok tabular\">{} {}</span>",
            snap.loaded_models.len(),
            if lang == Lang::Tr { "açık" } else { "active" }
        )
    };
    out.push_str("<article class=\"card card-flex\">");
    let _ = write!(
        out,
        "<div class=\"card-title\"><span>{}</span>{active_badge}</div><div class=\"card-body\">",
        esc_html(tr(lang, "ck_loaded_ai")),
    );
    if snap.loaded_models.is_empty() {
        let _ = write!(
            out,
            "<div class=\"muted\">{}</div>",
            esc_html(tr(lang, "ck_no_loaded"))
        );
    } else {
        for (name, sz) in &snap.loaded_models {
            let _ = write!(
                out,
                "<div class=\"kv-row\"><strong>{}</strong><span class=\"badge b-ok tabular\">{}</span></div>",
                esc_html(name),
                esc_html(&fmt_bytes(*sz))
            );
        }
    }
    if !snap.engines.is_empty() {
        out.push_str("<div class=\"sub-section mt-8\">");
        for eng in &snap.engines {
            let bcls = if eng.active {
                "badge b-ok"
            } else {
                "badge b-norm"
            };
            let _ = write!(
                out,
                "<div class=\"kv-row\"><span>{}</span><span class=\"{bcls}\">{}</span></div>",
                esc_html(&eng.name),
                esc_html(&eng.detail)
            );
        }
        out.push_str("</div>");
    } else if snap.loaded_models.is_empty() {
        let _ = write!(
            out,
            "<div class=\"muted mt-8\">{}</div>",
            esc_html(tr(lang, "ck_no_engines"))
        );
    }
    let _ = write!(
        out,
        "</div><div class=\"card-actions\"><button type=\"button\" class=\"btn btn-sm\" data-action=\"unload-ollama\"{}>{}</button></div></article>",
        if snap.loaded_models.is_empty() { " disabled" } else { "" },
        esc_html(tr(lang, "btn_unload_ai")),
    );

    out.push_str("<article class=\"card\">");
    let _ = write!(
        out,
        "<div class=\"card-title\"><span>{}</span></div>",
        esc_html(tr(lang, "ck_top_apps"))
    );
    for (idx, p) in snap.top_procs.iter().take(5).enumerate() {
        let quit_btn = if p.can_close {
            format!(
                "<button type=\"button\" class=\"btn btn-sm\" data-action=\"quit-single-app\" data-arg=\"{}\">{}</button>",
                esc_html(&p.name),
                esc_html(tr(lang, "btn_quit_app"))
            )
        } else {
            String::new()
        };
        let _ = write!(
            out,
            "<div class=\"kv-row\"><span>{}. {}</span><div class=\"row-actions\"><strong class=\"tabular\">{}</strong>{quit_btn}</div></div>",
            idx + 1,
            esc_html(&p.name),
            esc_html(&fmt_bytes(p.mem_bytes)),
        );
    }
    out.push_str("</article></div>");

    // Extra Accordion: Temperature Sensors (localized names, collapsed by default)
    if !snap.sensors.is_empty() {
        let _ = write!(
            out,
            "<div class=\"group-label\">{}</div>",
            if lang == Lang::Tr {
                "Donanım Ayrıntıları"
            } else {
                "Hardware Details"
            }
        );
        let sensor_meta = format!(
            "{} · {} {}",
            cpu_t,
            snap.sensors.len(),
            if lang == Lang::Tr {
                "sensör"
            } else {
                "sensors"
            }
        );
        let _ = write!(
            out,
            "<details class=\"acc-group\" data-acc=\"ck-sensors\"><summary class=\"acc-summary\"><span class=\"acc-title\">{}</span><span class=\"acc-meta tabular\">{}</span></summary><div class=\"acc-body\">",
            esc_html(tr(lang, "ck_sensors")),
            esc_html(&sensor_meta),
        );
        for cat in ["CPU", "GPU", "Sistem", "Disk Sürücüleri"] {
            let group: Vec<_> = snap.sensors.iter().filter(|s| s.category == cat).collect();
            if group.is_empty() {
                continue;
            }
            let vals: Vec<f64> = group
                .iter()
                .filter_map(|s| s.temp_c.copied_value())
                .collect();
            let summary_metric = if vals.is_empty() {
                Metric::Unavailable("".into())
            } else {
                let avg = vals.iter().sum::<f64>() / vals.len() as f64;
                Metric::Value((avg * 10.0).round() / 10.0)
            };
            let summary_temp = fmt_temp_metric(
                &summary_metric,
                input.prefs.temp_unit_f,
                input.prefs.temp_precise,
                lang,
            );
            let cat_label = display_sensor_category(cat, lang);
            let cat_slug = match cat {
                "CPU" => "cpu",
                "GPU" => "gpu",
                "Sistem" => "system",
                "Disk Sürücüleri" => "storage",
                _ => cat,
            };
            let count_unit = if lang == Lang::Tr {
                "sensör"
            } else {
                "sensors"
            };
            let _ = write!(
                out,
                "<details class=\"acc-group mt-8\" data-acc=\"sen-{}\"><summary class=\"acc-summary\"><span class=\"acc-title\">{}</span><span class=\"acc-meta tabular\">{} · {} {}</span></summary><div class=\"acc-body\">",
                esc_html(cat_slug),
                esc_html(&cat_label),
                esc_html(&summary_temp),
                group.len(),
                count_unit,
            );
            for sn in group {
                let val = fmt_temp_metric(
                    &sn.temp_c,
                    input.prefs.temp_unit_f,
                    input.prefs.temp_precise,
                    lang,
                );
                let localized = display_sensor_name(&sn.name, lang);
                let _ = write!(
                    out,
                    "<div class=\"kv-row\"><span>{}</span><strong class=\"tabular\">{}</strong></div>",
                    esc_html(&localized),
                    esc_html(&val),
                );
            }
            out.push_str("</div></details>");
        }
        out.push_str("</div></details>");
    }
}

fn render_models(out: &mut String, input: &UiRenderInput) {
    let lang = input.lang;
    let count_badge = input
        .inventory
        .as_ref()
        .map(|inv| {
            format!(
                "{} {} · {}",
                inv.models.len(),
                if lang == Lang::Tr { "model" } else { "models" },
                fmt_bytes(inv.unique_disk_bytes)
            )
        })
        .unwrap_or_else(|| "--".into());

    let _ = write!(
        out,
        "<header class=\"page-header\"><div><h1 class=\"page-title\">{}</h1><p class=\"page-sub\">{}</p></div><div class=\"row-actions\"><span class=\"badge b-norm tabular\">{}</span><button type=\"button\" class=\"btn btn-sm\" data-action=\"refresh-models\">{}</button></div></header>",
        esc_html(tr(lang, "tab_models")),
        esc_html(tr(lang, "sub_models")),
        esc_html(&count_badge),
        esc_html(tr(lang, "btn_refresh")),
    );

    out.push_str("<article class=\"card\">");
    match input.inventory.as_ref() {
        None => {
            let _ = write!(
                out,
                "<p class=\"muted\">{}</p>",
                esc_html(tr(lang, "state_loading"))
            );
        }
        Some(inv) if inv.models.is_empty() => {
            let _ = write!(
                out,
                "<div class=\"empty-box\"><strong>{}</strong><p class=\"muted\">{}</p></div>",
                esc_html(tr(lang, "md_empty_title")),
                esc_html(tr(lang, "md_empty_step")),
            );
        }
        Some(inv) => {
            for (idx, m) in inv.models.iter().enumerate() {
                let st_badge = match m.state {
                    ModelState::Loaded => format!(
                        "<span class=\"badge b-ok\">{}</span>",
                        esc_html(tr(lang, "md_state_loaded"))
                    ),
                    ModelState::OnDisk => format!(
                        "<span class=\"badge b-norm\">{}</span>",
                        esc_html(tr(lang, "md_state_disk"))
                    ),
                };
                let quant = m
                    .quantization
                    .as_deref()
                    .map(|q| format!(" · {}", esc_html(q)))
                    .unwrap_or_default();
                let shared_txt = if m.shared_size_bytes > 0 {
                    format!(
                        " · {} {}",
                        fmt_bytes(m.net_reclaimable_bytes),
                        if lang == Lang::Tr { "boşalır" } else { "net" }
                    )
                } else {
                    String::new()
                };
                let del_btns = if m.can_delete {
                    format!(
                        "<button type=\"button\" class=\"btn btn-sm\" data-action=\"plan-safe-delete\" data-arg=\"{idx}\">{}</button><button type=\"button\" class=\"btn btn-sm danger\" data-action=\"plan-clean-delete\" data-arg=\"{idx}\">{}</button>",
                        esc_html(tr(lang, "btn_safe_delete")),
                        esc_html(tr(lang, "btn_clean_delete")),
                    )
                } else {
                    String::new()
                };
                let _ = write!(
                    out,
                    "<div class=\"kv-row\"><div class=\"row-main\"><strong>{}</strong> {st_badge}<div class=\"muted tabular\">{} · {}{}{}</div></div><div class=\"row-actions\"><button type=\"button\" class=\"btn btn-sm\" data-action=\"inspect-model\" data-arg=\"{idx}\">{}</button><button type=\"button\" class=\"btn btn-sm\" data-action=\"diagnose-model\" data-arg=\"{idx}\">{}</button>{del_btns}</div></div>",
                    esc_html(&m.name),
                    esc_html(&m.provider_label),
                    esc_html(&fmt_bytes(m.total_size_bytes)),
                    esc_html(&shared_txt),
                    quant,
                    esc_html(tr(lang, "btn_path")),
                    esc_html(tr(lang, "btn_fit")),
                );
            }
        }
    }
    out.push_str("</article>");

    let _ = write!(
        out,
        "<div class=\"group-label\">{}</div>",
        if lang == Lang::Tr {
            "Ek Araçlar"
        } else {
            "Extra Tools"
        }
    );

    // Accordion 1: File Locations
    let selected_model = input
        .selected_model_idx
        .and_then(|i| input.inventory.as_ref().and_then(|inv| inv.models.get(i)));
    let path_meta = selected_model
        .map(|m| m.name.as_str())
        .unwrap_or(if lang == Lang::Tr {
            "Model seçilmedi"
        } else {
            "No model selected"
        });
    let _ = write!(
        out,
        "<details class=\"acc-group\" data-acc=\"mod-paths\"><summary class=\"acc-summary\"><span class=\"acc-title\">{}</span><span class=\"acc-meta\">{}</span></summary><div class=\"acc-body\">",
        esc_html(tr(lang, "md_path_inspector")),
        esc_html(path_meta),
    );
    if let Some(m) = selected_model {
        let ppath = m.primary_path.as_deref().unwrap_or("");
        if !ppath.is_empty() {
            let _ = write!(
                out,
                "<div class=\"kv-row\"><strong>{}</strong><div class=\"row-actions\"><button type=\"button\" class=\"btn btn-sm\" data-action=\"reveal-path\" data-arg=\"{}\">{}</button><button type=\"button\" class=\"btn btn-sm\" data-action=\"copy-text\" data-arg=\"{}\">{}</button></div></div>",
                esc_html(&m.name),
                esc_html(ppath),
                esc_html(tr(lang, "btn_finder")),
                esc_html(ppath),
                esc_html(tr(lang, "btn_copy_path")),
            );
            if let Some(ref target) = m.symlink_target {
                let _ = write!(
                    out,
                    "<div class=\"mt-8\"><code class=\"path\">{} → {}</code></div>",
                    esc_html(ppath),
                    esc_html(target)
                );
            } else {
                let _ = write!(
                    out,
                    "<div class=\"mt-8\"><code class=\"path\">{}</code></div>",
                    esc_html(ppath)
                );
            }
        }
        for f in m.files.iter().take(8) {
            let disp = match &f.symlink_target {
                Some(t) if f.is_symlink => format!("{} → {}", f.path, t),
                _ => f.path.clone(),
            };
            let _ = write!(
                out,
                "<div class=\"muted tabular mt-8\"><code class=\"path\">{}</code> ({})</div>",
                esc_html(&disp),
                esc_html(&fmt_bytes(f.size_bytes))
            );
        }
    } else {
        let _ = write!(
            out,
            "<p class=\"muted\">{}</p>",
            esc_html(tr(lang, "md_path_hint"))
        );
    }
    out.push_str("</div></details>");

    // Accordion 2: Memory Fit & GGUF vs MLX Calculator
    const GIB: u64 = 1024 * 1024 * 1024;
    let cls_key = if input.kv_calc_class.is_empty() {
        "8b"
    } else {
        input.kv_calc_class.as_str()
    };
    let (w_bytes, layers, kv_heads, head_dim) = match cls_key {
        "3b" => ((2.2 * GIB as f64) as u64, 28, 8, 128),
        "14b" => ((8.6 * GIB as f64) as u64, 48, 8, 128),
        "32b" => ((19.2 * GIB as f64) as u64, 64, 8, 128),
        _ => ((4.9 * GIB as f64) as u64, 32, 8, 128),
    };
    let prec = KvCachePrecision::parse(if input.kv_calc_precision.is_empty() {
        "q8_0"
    } else {
        input.kv_calc_precision.as_str()
    });
    let eff_budget = input
        .snapshot
        .as_ref()
        .map(|s| {
            let gpu = s.gpu_budget_bytes.copied_value().unwrap_or(0);
            let avail = s.memory.value().map(|m| m.available_bytes).unwrap_or(0);
            let loaded: u64 = s.loaded_models.iter().map(|(_, sz)| *sz).sum();
            let ram_eff = avail.saturating_add(loaded);
            if gpu > 0 {
                gpu.min(ram_eff)
            } else {
                ram_eff
            }
        })
        .unwrap_or(0);
    let matrix =
        compute_kv_comparison_matrix(w_bytes, layers, kv_heads, head_dim, prec, eff_budget);

    let calc_meta = if let Some(ref fit) = input.fit_diagnosis {
        let status_lbl = match fit.status {
            FitStatus::Comfortable => tr(lang, "fit_comfortable"),
            FitStatus::Tight => tr(lang, "fit_tight"),
            FitStatus::DoesNotFit => tr(lang, "fit_does_not_fit"),
        };
        format!("{} · {}", fit.model_name, status_lbl)
    } else {
        format!(
            "{}: {}",
            if lang == Lang::Tr {
                "Bütçe"
            } else {
                "Budget"
            },
            fmt_bytes(eff_budget)
        )
    };

    let _ = write!(
        out,
        "<details class=\"acc-group mt-8\" data-acc=\"mod-calc\"><summary class=\"acc-summary\"><span class=\"acc-title\">{}</span><span class=\"acc-meta tabular\">{}</span></summary><div class=\"acc-body\">",
        esc_html(tr(lang, "md_kv_calc")),
        esc_html(&calc_meta),
    );

    if let Some(ref fit) = input.fit_diagnosis {
        let (badge_cls, badge_lbl) = match fit.status {
            FitStatus::Comfortable => ("badge b-ok", tr(lang, "fit_comfortable")),
            FitStatus::Tight => ("badge b-warn", tr(lang, "fit_tight")),
            FitStatus::DoesNotFit => ("badge b-crit", tr(lang, "fit_does_not_fit")),
        };
        let reason = if lang == Lang::Tr {
            &fit.reason_tr
        } else {
            &fit.reason_en
        };
        let rec_html = fit
            .single_recommendation
            .as_ref()
            .map(|r| {
                let title = if lang == Lang::Tr {
                    &r.title_tr
                } else {
                    &r.title_en
                };
                format!(
                    "<div class=\"mt-8\"><strong>{}</strong> <span class=\"muted tabular\">(~{})</span></div>",
                    esc_html(title),
                    esc_html(&fmt_bytes(r.estimated_savings_bytes))
                )
            })
            .unwrap_or_default();
        let breakdown = if lang == Lang::Tr {
            format!(
                "Model: {} · Sohbet belleği: {} · Sistem payı: {} · Toplam: {} / Bütçe: {}",
                fmt_bytes(fit.weights_bytes),
                fmt_bytes(fit.kv_cache_bytes),
                fmt_bytes(fit.runtime_overhead_bytes),
                fmt_bytes(fit.total_required_bytes),
                fmt_bytes(fit.effective_budget_bytes),
            )
        } else {
            format!(
                "Weights: {} · KV Cache: {} · Overhead: {} · Total: {} / Budget: {}",
                fmt_bytes(fit.weights_bytes),
                fmt_bytes(fit.kv_cache_bytes),
                fmt_bytes(fit.runtime_overhead_bytes),
                fmt_bytes(fit.total_required_bytes),
                fmt_bytes(fit.effective_budget_bytes),
            )
        };
        let _ = write!(
            out,
            "<div class=\"callout\"><div class=\"kv-row\"><strong>{}</strong><span class=\"{badge_cls}\">{}</span></div><p>{}</p><div class=\"muted tabular\">{}</div>{rec_html}</div>",
            esc_html(&fit.model_name),
            esc_html(badge_lbl),
            esc_html(reason),
            esc_html(&breakdown),
        );
    }

    let cls_btn = |k: &str, lbl: &str| {
        let c = if cls_key == k {
            "btn btn-sm primary"
        } else {
            "btn btn-sm"
        };
        format!("<button type=\"button\" class=\"{c}\" data-action=\"kv-calc-class\" data-arg=\"{k}\">{lbl}</button>")
    };
    let kv_btn = |k: &str, lbl: &str| {
        let c = if prec.as_env_str() == k {
            "btn btn-sm primary"
        } else {
            "btn btn-sm"
        };
        format!("<button type=\"button\" class=\"{c}\" data-action=\"kv-calc-prec\" data-arg=\"{k}\">{lbl}</button>")
    };

    let _ = write!(
        out,
        "<div class=\"kv-row mt-8\"><div class=\"row-actions\">{}{}{}{}</div><div class=\"row-actions\">{}{}{}</div></div>",
        cls_btn("3b", "3B–4B"),
        cls_btn("8b", "7B–8B"),
        cls_btn("14b", "14B"),
        cls_btn("32b", "32B"),
        kv_btn("f16", "f16"),
        kv_btn("q8_0", "q8_0"),
        kv_btn("q4_0", "q4_0"),
    );
    for row in matrix {
        let g_cls = if row.gguf_fits {
            "badge b-ok tabular"
        } else {
            "badge b-crit tabular"
        };
        let m_cls = if row.mlx_fits {
            "badge b-ok tabular"
        } else {
            "badge b-crit tabular"
        };
        let _ = write!(
            out,
            "<div class=\"kv-row\"><span class=\"tabular\"><strong>{}K {}</strong> <span class=\"muted\">({}: {})</span></span><div class=\"row-actions\"><span class=\"{g_cls}\">GGUF Q4: {}</span><span class=\"{m_cls}\">MLX 4-bit: {}</span></div></div>",
            row.context_length / 1024,
            if lang == Lang::Tr { "bağlam" } else { "context" },
            if lang == Lang::Tr { "sohbet belleği" } else { "KV" },
            esc_html(&fmt_bytes(row.kv_bytes)),
            esc_html(&fmt_bytes(row.gguf_total_bytes)),
            esc_html(&fmt_bytes(row.mlx_total_bytes)),
        );
    }
    out.push_str("</div></details>");
}

fn render_storage(out: &mut String, input: &UiRenderInput) {
    let lang = input.lang;
    let total_cache_lbl = input
        .storage
        .as_ref()
        .map(|s| fmt_bytes(s.total_cache_bytes))
        .unwrap_or_else(|| "--".into());

    let _ = write!(
        out,
        "<header class=\"page-header\"><div><h1 class=\"page-title\">{}</h1><p class=\"page-sub\">{}</p></div><div class=\"row-actions\"><span class=\"badge b-norm tabular\">{}</span><button type=\"button\" class=\"btn btn-sm primary\" data-action=\"scan-storage\">{}</button></div></header>",
        esc_html(tr(lang, "tab_storage")),
        esc_html(tr(lang, "sub_storage")),
        esc_html(&total_cache_lbl),
        esc_html(tr(lang, "st_scan_btn")),
    );

    out.push_str("<article class=\"card\">");
    let _ = write!(
        out,
        "<div class=\"card-title\"><span>{}</span></div>",
        esc_html(tr(lang, "st_caches_title")),
    );
    match input.storage.as_ref() {
        None => {
            let _ = write!(
                out,
                "<p class=\"muted\">{}</p>",
                if lang == Lang::Tr {
                    "Önbellekler taranıyor. Seçtiğin dosyalar kalıcı olarak silinmez, Çöp Sepeti'ne taşınır."
                } else {
                    "Scanning caches. Selected files are never permanently deleted; they move to macOS Trash."
                }
            );
        }
        Some(st) => {
            let active_cats: Vec<_> = st.categories.iter().filter(|c| c.size_bytes > 0).collect();
            if active_cats.is_empty() {
                let _ = write!(
                    out,
                    "<p class=\"muted\">{}</p>",
                    if lang == Lang::Tr {
                        "Taranan önbellek klasörleri temiz."
                    } else {
                        "All scanned cache folders are clean."
                    }
                );
            } else {
                for cat in active_cats {
                    let (name, desc) = if lang == Lang::Tr {
                        (&cat.name_tr, &cat.description_tr)
                    } else {
                        (&cat.name_en, &cat.description_en)
                    };
                    let joined = cat.paths.join("\n");
                    let first_path = cat.paths.first().map(String::as_str).unwrap_or("");
                    let _ = write!(
                        out,
                        "<div class=\"kv-row\"><div class=\"row-main\"><strong>{}</strong><div class=\"muted\">{}</div><div class=\"muted tabular\">{} {}</div></div><div class=\"row-actions\"><strong class=\"tabular\">{}</strong><button type=\"button\" class=\"btn btn-sm\" data-action=\"reveal-storage\" data-arg=\"{}\">{}</button><button type=\"button\" class=\"btn btn-sm danger\" data-action=\"plan-trash-paths\" data-arg=\"{}\">{}</button></div></div>",
                        esc_html(name),
                        esc_html(desc),
                        cat.item_count,
                        if lang == Lang::Tr { "öğe" } else { "items" },
                        esc_html(&fmt_bytes(cat.size_bytes)),
                        esc_html(first_path),
                        esc_html(tr(lang, "btn_finder")),
                        esc_html(&joined),
                        esc_html(tr(lang, "st_trash_btn")),
                    );
                }
            }
        }
    }
    out.push_str("</article>");

    let _ = write!(
        out,
        "<div class=\"group-label\">{}</div>",
        if lang == Lang::Tr {
            "Diğer Temizlik Araçları"
        } else {
            "More Cleanup Tools"
        }
    );

    // Accordion 1: Large Files (500 MB+)
    let large_meta = match input.storage.as_ref() {
        Some(st) if !st.large_files.is_empty() => format!(
            "{} {} · {}",
            st.large_files.len(),
            if lang == Lang::Tr { "dosya" } else { "files" },
            fmt_bytes(st.total_large_files_bytes)
        ),
        Some(_) => {
            if lang == Lang::Tr {
                "Bulunmadı".into()
            } else {
                "None found".into()
            }
        }
        None => "--".into(),
    };
    let _ = write!(
        out,
        "<details class=\"acc-group\" data-acc=\"st-large\"><summary class=\"acc-summary\"><span class=\"acc-title\">{}</span><span class=\"acc-meta tabular\">{}</span></summary><div class=\"acc-body\">",
        esc_html(tr(lang, "st_large_title")),
        esc_html(&large_meta),
    );
    match input.storage.as_ref() {
        Some(st) if !st.large_files.is_empty() => {
            for f in st.large_files.iter().take(10) {
                let folder_tr = match (lang, f.folder_label.as_str()) {
                    (Lang::Tr, "Downloads") => "İndirilenler",
                    (Lang::Tr, "Desktop") => "Masaüstü",
                    _ => f.folder_label.as_str(),
                };
                let _ = write!(
                    out,
                    "<div class=\"kv-row\"><div class=\"row-main\"><strong>{}</strong><div class=\"muted\">{}</div></div><div class=\"row-actions\"><strong class=\"tabular\">{}</strong><button type=\"button\" class=\"btn btn-sm\" data-action=\"reveal-storage\" data-arg=\"{}\">{}</button><button type=\"button\" class=\"btn btn-sm danger\" data-action=\"plan-trash-paths\" data-arg=\"{}\">{}</button></div></div>",
                    esc_html(&f.name),
                    esc_html(folder_tr),
                    esc_html(&fmt_bytes(f.size_bytes)),
                    esc_html(&f.path),
                    esc_html(tr(lang, "btn_finder")),
                    esc_html(&f.path),
                    esc_html(tr(lang, "st_trash_btn")),
                );
            }
        }
        _ => {
            let _ = write!(
                out,
                "<p class=\"muted\">{}</p>",
                if lang == Lang::Tr {
                    "İndirilenler ve Masaüstü klasörlerinde 500 MB üzerinde dosya bulunmadı."
                } else {
                    "No files over 500 MB found in Downloads or Desktop."
                }
            );
        }
    }
    out.push_str("</div></details>");

    // Accordion 2: App Leftovers
    let apps_meta = match input.storage.as_ref() {
        Some(st) => format!(
            "{} {}",
            st.installed_apps.len(),
            if lang == Lang::Tr { "uygulama" } else { "apps" }
        ),
        None => "--".into(),
    };
    let _ = write!(
        out,
        "<details class=\"acc-group mt-8\" data-acc=\"st-apps\"><summary class=\"acc-summary\"><span class=\"acc-title\">{}</span><span class=\"acc-meta tabular\">{}</span></summary><div class=\"acc-body\">",
        esc_html(tr(lang, "st_apps_title")),
        esc_html(&apps_meta),
    );
    if let Some(ref st) = input.storage {
        if st.installed_apps.is_empty() {
            let _ = write!(
                out,
                "<p class=\"muted\">{}</p>",
                if lang == Lang::Tr {
                    "Uygulamalar klasöründe incelenecek üçüncü parti uygulama bulunmadı."
                } else {
                    "No third-party apps found in /Applications."
                }
            );
        } else {
            let select_app_aria = if lang == Lang::Tr {
                "Uygulama Seç"
            } else {
                "Select Application"
            };
            let _ = write!(
                out,
                "<div class=\"form-inline mt-8\"><select id=\"appLeftoverSelect\" class=\"input\" aria-label=\"{}\">",
                esc_html(select_app_aria),
            );
            for app in &st.installed_apps {
                let _ = write!(
                    out,
                    "<option value=\"{}\">{}</option>",
                    esc_html(&app.app_path),
                    esc_html(&app.name),
                );
            }
            let _ = write!(
                out,
                "</select><button type=\"button\" class=\"btn btn-sm primary\" data-action=\"scan-app-leftovers\">{}</button></div>",
                esc_html(tr(lang, "st_inspect_leftovers"))
            );
        }
    } else {
        let _ = write!(
            out,
            "<p class=\"muted\">{}</p>",
            if lang == Lang::Tr {
                "Uygulamaların geride bıraktığı dosyaları görmek için önce yukarıdan tarama yap."
            } else {
                "Run a storage scan first, then choose an app to inspect its ~/Library leftovers."
            }
        );
    }

    if let Some(ref plan) = input.app_leftover_plan {
        out.push_str("<div class=\"callout mt-8\">");
        let _ = write!(
            out,
            "<div class=\"kv-row\"><strong>{}</strong><span class=\"badge b-norm tabular\">{}</span></div>",
            esc_html(&plan.app_name),
            esc_html(&fmt_bytes(plan.total_reclaimable_bytes)),
        );
        if plan.leftovers.is_empty() {
            let _ = write!(
                out,
                "<div class=\"muted\">{}</div>",
                if lang == Lang::Tr {
                    "Bu uygulamaya ait artık dosya bulunmadı."
                } else {
                    "No matching leftovers found for this app."
                }
            );
        } else {
            let joined = plan
                .leftovers
                .iter()
                .map(|l| l.path.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            for item in plan.leftovers.iter().take(8) {
                let _ = write!(
                    out,
                    "<div class=\"kv-row\"><span class=\"row-main\"><span class=\"muted\">[{}]</span> <code class=\"path\">{}</code></span><strong class=\"tabular\">{}</strong></div>",
                    esc_html(&item.location_label),
                    esc_html(&item.path),
                    esc_html(&fmt_bytes(item.size_bytes)),
                );
            }
            let _ = write!(
                out,
                "<div class=\"row-actions mt-8\"><button type=\"button\" class=\"btn btn-sm danger\" data-action=\"plan-trash-paths\" data-arg=\"{}\">{}</button></div>",
                esc_html(&joined),
                esc_html(tr(lang, "st_trash_btn")),
            );
        }
        out.push_str("</div>");
    }
    out.push_str("</div></details>");

    // Accordion 3: Zero-Leftover EXIS Uninstaller
    let _ = write!(
        out,
        "<details class=\"acc-group mt-8\" data-acc=\"st-uninstall\"><summary class=\"acc-summary\"><span class=\"acc-title\">{}</span><span class=\"acc-meta\">{}</span></summary><div class=\"acc-body\"><p class=\"muted\">{}</p><div class=\"row-actions mt-8\"><button type=\"button\" class=\"btn btn-sm danger\" data-action=\"open-uninstall-modal\">{}</button></div></div></details>",
        esc_html(tr(lang, "prefs_uninstall_title")),
        if lang == Lang::Tr { "Sıfır artık" } else { "Zero leftovers" },
        esc_html(tr(lang, "prefs_uninstall_desc")),
        esc_html(tr(lang, "btn_open_uninstall")),
    );
}

fn render_tuning(out: &mut String, input: &UiRenderInput) {
    let lang = input.lang;

    let _ = write!(
        out,
        "<header class=\"page-header\"><div><h1 class=\"page-title\">{}</h1><p class=\"page-sub\">{}</p></div></header>",
        esc_html(tr(lang, "tab_tuning")),
        esc_html(tr(lang, "sub_tuning")),
    );

    out.push_str("<article class=\"card\">");
    let _ = write!(
        out,
        "<div class=\"card-title\"><span>{}</span><span class=\"muted\">{}</span></div>",
        esc_html(tr(lang, "ai_profiles_title")),
        if lang == Lang::Tr {
            "Tüm değişiklikler yedeklenir"
        } else {
            "All changes are backed up"
        }
    );
    for (idx, p) in input.profiles.iter().enumerate() {
        let (name, summary) = if lang == Lang::Tr {
            (&p.name_tr, &p.summary_tr)
        } else {
            (&p.name_en, &p.summary_en)
        };
        let matches_live = input.ollama_tuning.as_ref().is_some_and(|t| {
            t.flash_attention == p.flash_attention
                && t.kv_cache_type == p.kv_cache_type.as_env_str()
                && t.keep_alive == p.keep_alive
                && t.max_loaded_models == p.max_loaded_models.to_string()
                && t.num_parallel == p.num_parallel.to_string()
        });
        let is_selected = input.selected_profile_idx == Some(idx);
        let row_cls = if is_selected {
            "kv-row profile-row selected"
        } else {
            "kv-row profile-row"
        };
        let live_badge = if matches_live {
            format!(
                "<span class=\"badge b-ok\">{}</span>",
                if lang == Lang::Tr { "Aktif" } else { "Active" }
            )
        } else {
            String::new()
        };
        let btn_html = if is_selected {
            format!(
                "<span class=\"badge b-norm\">{}</span>",
                esc_html(tr(lang, "badge_selected"))
            )
        } else {
            format!(
                "<button type=\"button\" class=\"btn btn-sm\" data-action=\"preview-profile\" data-arg=\"{idx}\">{}</button>",
                esc_html(tr(lang, "btn_select")),
            )
        };
        let meta_line = if lang == Lang::Tr {
            let warm_txt = if p.keep_alive == "0" {
                display_keep_alive(&p.keep_alive, lang)
            } else {
                format!("{} hazır", display_keep_alive(&p.keep_alive, lang))
            };
            format!(
                "{}K bağlam · {} önbellek · {} · en fazla {} token",
                p.recommended_context / 1024,
                p.kv_cache_type.as_env_str(),
                warm_txt,
                p.num_predict_cap
            )
        } else {
            let warm_txt = if p.keep_alive == "0" {
                display_keep_alive(&p.keep_alive, lang)
            } else {
                format!("{} warm", p.keep_alive)
            };
            format!(
                "{}K context · {} KV · {} · up to {} tok",
                p.recommended_context / 1024,
                p.kv_cache_type.as_env_str(),
                warm_txt,
                p.num_predict_cap
            )
        };
        let _ = write!(
            out,
            "<div class=\"{row_cls}\"><div class=\"row-main\"><strong>{}</strong><div class=\"muted\">{}</div><div class=\"muted tabular\">{}</div></div><div class=\"row-actions\">{live_badge}{btn_html}</div></div>",
            esc_html(name),
            esc_html(summary),
            esc_html(&meta_line),
        );
    }

    if let Some(ref diff) = input.pending_diff {
        out.push_str("<div class=\"callout mt-8\">");
        let _ = write!(
            out,
            "<strong>{}</strong>",
            if lang == Lang::Tr {
                "Uygulanacak Değişiklikler (Eski → Yeni):"
            } else {
                "Pending Changes (Old → New):"
            }
        );
        if diff.entries.is_empty() {
            let _ = write!(
                out,
                "<div class=\"muted mt-8\">{}</div>",
                if lang == Lang::Tr {
                    "Ollama zaten bu ayarlarla çalışıyor. İstersen yeniden başlatarak tazeleyebilirsin."
                } else {
                    "Ollama already matches these settings. You can still restart to refresh."
                }
            );
        } else {
            let none_lbl = if lang == Lang::Tr { "(yok)" } else { "(none)" };
            let remove_lbl = if lang == Lang::Tr {
                "(kaldır)"
            } else {
                "(remove)"
            };
            for d in &diff.entries {
                let _ = write!(
                    out,
                    "<div class=\"tabular mt-8\"><code>{}</code>: {} → <strong>{}</strong></div>",
                    esc_html(&d.key),
                    esc_html(d.old_value.as_deref().unwrap_or(none_lbl)),
                    esc_html(d.new_value.as_deref().unwrap_or(remove_lbl)),
                );
            }
        }
        let _ = write!(
            out,
            "<div class=\"row-actions mt-8\"><button type=\"button\" class=\"btn primary btn-sm\" data-action=\"apply-pending-diff\">{}</button><button type=\"button\" class=\"btn btn-sm\" data-action=\"cancel-pending-diff\">{}</button></div></div>",
            esc_html(tr(lang, "btn_apply_now")),
            esc_html(tr(lang, "btn_cancel")),
        );
    }

    if !input.journal.is_empty() {
        let _ = write!(
            out,
            "<div class=\"callout mt-8\"><div class=\"kv-row\"><span>{}</span><div class=\"row-actions\"><button type=\"button\" class=\"btn btn-sm\" data-action=\"undo-last-tx\">{}</button><button type=\"button\" class=\"btn btn-sm\" data-action=\"open-backups\">{}</button></div></div></div>",
            if lang == Lang::Tr {
                format!("{} ayar değişikliği yedeklendi.", input.journal.len())
            } else {
                format!("{} setting change(s) backed up.", input.journal.len())
            },
            esc_html(tr(lang, "btn_undo_last")),
            if lang == Lang::Tr { "Yedekleri Gör →" } else { "View Backups →" },
        );
    }
    out.push_str("</article>");

    let _ = write!(
        out,
        "<div class=\"group-label\">{}</div>",
        if lang == Lang::Tr {
            "Gelişmiş Araçlar"
        } else {
            "Advanced Tools"
        }
    );

    // Accordion 1: Advanced Ollama Settings & Service Control
    let adv_meta = input
        .ollama_tuning
        .as_ref()
        .map(|t| {
            format!(
                "{} · {}",
                t.kv_cache_type,
                display_keep_alive(&t.keep_alive, lang)
            )
        })
        .unwrap_or_else(|| "Ollama".into());
    let _ = write!(
        out,
        "<details class=\"acc-group\" data-acc=\"ai-advanced\"><summary class=\"acc-summary\"><span class=\"acc-title\">{}</span><span class=\"acc-meta tabular\">{}</span></summary><div class=\"acc-body\">",
        if lang == Lang::Tr {
            "Gelişmiş Ollama Ayarları ve Servis"
        } else {
            "Advanced Ollama Settings & Service"
        },
        esc_html(&adv_meta),
    );
    let _ = write!(
        out,
        "<div class=\"kv-row\"><strong>{}</strong><div class=\"row-actions\"><button type=\"button\" class=\"btn btn-sm\" data-action=\"ctrl-ollama\" data-arg=\"start\">{}</button><button type=\"button\" class=\"btn btn-sm\" data-action=\"ctrl-ollama\" data-arg=\"restart\">{}</button><button type=\"button\" class=\"btn btn-sm danger\" data-action=\"ctrl-ollama\" data-arg=\"stop\">{}</button></div></div>",
        if lang == Lang::Tr { "Ollama Servisi" } else { "Ollama Service" },
        if lang == Lang::Tr { "Başlat" } else { "Start" },
        if lang == Lang::Tr { "Yeniden Başlat" } else { "Restart" },
        if lang == Lang::Tr { "Durdur" } else { "Stop" },
    );
    if let Some(ref t) = input.ollama_tuning {
        let fa_chk = if t.flash_attention { " checked" } else { "" };
        let opt = |cur: &str, val: &str, lbl: &str| {
            let sel = if cur == val { " selected" } else { "" };
            format!("<option value=\"{val}\"{sel}>{}</option>", esc_html(lbl))
        };
        let _ = write!(
            out,
            "<div class=\"kv-row\"><div class=\"row-main\"><strong>Flash Attention</strong><div class=\"muted\">{}</div></div><input type=\"checkbox\" id=\"manualFlashAttn\"{fa_chk} aria-label=\"Flash Attention\" /></div>",
            if lang == Lang::Tr {
                "Uzun sohbetlerde bellek kullanımını azaltır ve yanıt başlangıcını hızlandırır."
            } else {
                "Lowers memory usage and speeds up first-token latency on long contexts."
            }
        );
        let kv_aria = if lang == Lang::Tr {
            "KV Sıkıştırma"
        } else {
            "KV Cache Compression"
        };
        let keep_alive_aria = if lang == Lang::Tr {
            "Hazır Tutma Süresi"
        } else {
            "Keep Model Loaded For"
        };
        let max_models_aria = if lang == Lang::Tr {
            "Açık Model Sayısı"
        } else {
            "Max Simultaneously Loaded Models"
        };
        let num_parallel_aria = if lang == Lang::Tr {
            "Eşzamanlı İstek"
        } else {
            "Concurrent Request Slots"
        };
        let _ = write!(
            out,
            "<div class=\"kv-row\"><div class=\"row-main\"><strong>{}</strong><div class=\"muted\">{}</div></div><select id=\"manualKvCache\" class=\"input input-med\" aria-label=\"{}\">{}{}{}</select></div>",
            if lang == Lang::Tr { "Sohbet Belleği Sıkıştırması (KV)" } else { "KV Cache Compression" },
            if lang == Lang::Tr {
                "q8_0 kaliteyi koruyarak sohbet belleğini yarı yarıya azaltır. q4_0 daha fazla alan açar."
            } else {
                "q8_0 cuts KV memory by ~47% with minimal quality loss; q4_0 saves ~72%."
            },
            esc_html(kv_aria),
            opt(&t.kv_cache_type, "f16", if lang == Lang::Tr { "f16 (Varsayılan)" } else { "f16 (Default)" }),
            opt(&t.kv_cache_type, "q8_0", if lang == Lang::Tr { "q8_0 (Önerilen · %47 tasarruf)" } else { "q8_0 (Recommended · 47% less)" }),
            opt(&t.kv_cache_type, "q4_0", if lang == Lang::Tr { "q4_0 (En hafif · %72 tasarruf)" } else { "q4_0 (Smallest · 72% less)" }),
        );
        let _ = write!(
            out,
            "<div class=\"kv-row\"><div class=\"row-main\"><strong>{}</strong><div class=\"muted\">{}</div></div><select id=\"manualKeepAlive\" class=\"input input-med\" aria-label=\"{}\">{}{}{}{}</select></div>",
            if lang == Lang::Tr { "Bellekte Kalma Süresi" } else { "Keep Model Loaded For" },
            if lang == Lang::Tr {
                "\"Hemen kapat\" yanıt bitince belleği boşaltır. 15 dakika ardışık sorularda bekleme süresini azaltır."
            } else {
                "Unload now frees RAM immediately; 15m keeps the model warm between replies."
            },
            esc_html(keep_alive_aria),
            opt(&t.keep_alive, "0", if lang == Lang::Tr { "Hemen kapat" } else { "Unload now" }),
            opt(&t.keep_alive, "5m", if lang == Lang::Tr { "5 dakika" } else { "5 minutes" }),
            opt(&t.keep_alive, "15m", if lang == Lang::Tr { "15 dakika" } else { "15 minutes" }),
            opt(&t.keep_alive, "30m", if lang == Lang::Tr { "30 dakika" } else { "30 minutes" }),
        );
        let _ = write!(
            out,
            "<div class=\"kv-row\"><div class=\"row-main\"><strong>{}</strong><div class=\"muted\">{}</div></div><select id=\"manualMaxModels\" class=\"input input-med\" aria-label=\"{}\">{}{}{}</select></div>",
            if lang == Lang::Tr { "Aynı Anda Açık Model Sayısı" } else { "Max Simultaneously Loaded Models" },
            if lang == Lang::Tr {
                "16 GB bellekli Mac'lerde 1 önerilir. Birden fazla model açmak diske taşmaya ve yavaşlamaya yol açar."
            } else {
                "Keep at 1 on 16 GB Macs to avoid overflowing GPU memory into slow SSD swap."
            },
            esc_html(max_models_aria),
            opt(&t.max_loaded_models, "1", if lang == Lang::Tr { "1 model (Önerilen)" } else { "1 model (Recommended)" }),
            opt(&t.max_loaded_models, "2", if lang == Lang::Tr { "2 model (24 GB+)" } else { "2 models (24 GB+)" }),
            opt(&t.max_loaded_models, "3", if lang == Lang::Tr { "3 model (48 GB+)" } else { "3 models (48 GB+)" }),
        );
        let _ = write!(
            out,
            "<div class=\"kv-row\"><div class=\"row-main\"><strong>{}</strong><div class=\"muted\">{}</div></div><select id=\"manualNumParallel\" class=\"input input-med\" aria-label=\"{}\">{}{}{}</select></div>",
            if lang == Lang::Tr { "Aynı Anda İstek Sayısı" } else { "Concurrent Request Slots" },
            if lang == Lang::Tr {
                "Kişisel kullanımda 1 bırakılmalıdır. Bu sayıyı artırmak bellek tüketimini katlar, tek sohbette hız kazandırmaz."
            } else {
                "Keep at 1 for personal use; higher values multiply KV RAM with no single-chat speedup."
            },
            esc_html(num_parallel_aria),
            opt(&t.num_parallel, "1", if lang == Lang::Tr { "1 (Kişisel kullanım)" } else { "1 (Single user)" }),
            opt(&t.num_parallel, "2", if lang == Lang::Tr { "2 (Çoklu istemci · 2× bellek)" } else { "2 (Multi-client · 2× KV)" }),
            opt(&t.num_parallel, "4", if lang == Lang::Tr { "4 (Sunucu · 4× bellek)" } else { "4 (Server · 4× KV)" }),
        );
        let _ = write!(
            out,
            "<div class=\"card-actions\"><button type=\"button\" class=\"btn btn-sm\" data-action=\"preview-manual-tuning\">{}</button><button type=\"button\" class=\"btn btn-sm primary\" data-action=\"apply-manual-tuning\">{}</button></div>",
            if lang == Lang::Tr { "Değişikliği Önizle" } else { "Preview Diff" },
            if lang == Lang::Tr { "Kaydet ve Yeniden Başlat" } else { "Save & Restart" },
        );
    }
    out.push_str("</div></details>");

    // Accordion 2: Live Prompt & Benchmark Lab
    let tps_unit = if lang == Lang::Tr {
        " tok/sn"
    } else {
        " tok/s"
    };
    let bench_meta = if let Some(b) = input.bench_after.as_ref().or(input.bench_before.as_ref()) {
        format!(
            "{} · {}",
            b.model,
            fmt_metric_f64(&b.gen_tokens_per_sec, tps_unit, 1, lang)
        )
    } else if lang == Lang::Tr {
        "Önce / Sonra karşılaştırma".into()
    } else {
        "Before / After benchmark".into()
    };
    let _ = write!(
        out,
        "<details class=\"acc-group mt-8\" data-acc=\"ai-bench\"><summary class=\"acc-summary\"><span class=\"acc-title\">{}</span><span class=\"acc-meta tabular\">{}</span></summary><div class=\"acc-body\">",
        if lang == Lang::Tr {
            "Canlı Hız ve Yanıt Testi"
        } else {
            "Live Prompt & Speed Benchmark"
        },
        esc_html(&bench_meta),
    );

    let models = input
        .snapshot
        .as_ref()
        .map(|s| s.installed_ollama_models.as_slice())
        .unwrap_or(&[]);
    let chosen_model = input
        .selected_bench_model
        .as_deref()
        .filter(|m| !m.is_empty())
        .or_else(|| models.first().map(String::as_str))
        .unwrap_or("");

    if models.is_empty() {
        let _ = write!(
            out,
            "<p class=\"muted\">{}</p>",
            if lang == Lang::Tr {
                "Hız testi yapmak için bilgisayarda kurulu bir Ollama modeli bulunmalıdır."
            } else {
                "Install at least one Ollama model to run live speed benchmarks."
            }
        );
    } else {
        let prompt_placeholder = if lang == Lang::Tr {
            "Test için bir soru yazabilirsin (boş bırakılırsa standart soru kullanılır)..."
        } else {
            "Optional custom prompt (leave blank for standard Apple Silicon benchmark)..."
        };
        let _ = write!(
            out,
            "<textarea id=\"benchCustomPrompt\" class=\"input textarea mt-8\" rows=\"2\" placeholder=\"{}\">{}</textarea>",
            esc_html(prompt_placeholder),
            esc_html(&input.custom_prompt),
        );
        out.push_str("<div class=\"form-inline mt-8\">");
        let bench_model_aria = if lang == Lang::Tr {
            "Test Modeli"
        } else {
            "Benchmark Model"
        };
        let _ = write!(
            out,
            "<select id=\"benchModelSelect\" class=\"input\" data-select=\"bench-model\" aria-label=\"{}\">",
            esc_html(bench_model_aria)
        );
        for m in models {
            let sel = if m == chosen_model { " selected" } else { "" };
            let _ = write!(
                out,
                "<option value=\"{}\"{sel}>{}</option>",
                esc_html(m),
                esc_html(m)
            );
        }
        out.push_str("</select>");
        let dis = if input.bench_running { " disabled" } else { "" };
        let run_lbl = if input.bench_running {
            if lang == Lang::Tr {
                "Ölçülüyor..."
            } else {
                "Benchmarking..."
            }
        } else if input.bench_before.is_none() {
            tr(lang, "btn_run_bench_before")
        } else {
            tr(lang, "btn_run_bench_after")
        };
        let _ = write!(
            out,
            "<button type=\"button\" class=\"btn primary btn-sm\" data-action=\"run-benchmark\"{dis}>{}</button>",
            esc_html(run_lbl)
        );
        if input.bench_before.is_some() || input.bench_after.is_some() {
            let _ = write!(
                out,
                "<button type=\"button\" class=\"btn btn-sm\" data-action=\"reset-benchmark\"{dis}>{}</button>",
                esc_html(tr(lang, "btn_reset_bench"))
            );
        }
        out.push_str("</div>");
    }

    match (&input.bench_before, &input.bench_after) {
        (None, None) => {
            let _ = write!(
                out,
                "<p class=\"muted mt-8\">{}</p>",
                if lang == Lang::Tr {
                    "Önce mevcut hızı ölç. Bir profil seçtikten sonra testi yineleyerek aradaki farkı gör."
                } else {
                    "Measure baseline speed first, apply a profile above, then re-measure to compare real tok/s, TTFT, and swap."
                }
            );
        }
        (Some(before), None) => {
            let _ = write!(
                out,
                "<div class=\"callout mt-8\"><strong>{} ({})</strong><div class=\"kv-row\"><span>{}</span><strong class=\"tabular\">{}</strong></div><div class=\"kv-row\"><span>{}</span><strong class=\"tabular\">{}</strong></div><div class=\"kv-row\"><span>{}</span><strong class=\"tabular\">{}</strong></div><div class=\"kv-row\"><span>{}</span><strong class=\"tabular\">{}</strong></div>",
                if lang == Lang::Tr { "İlk Ölçüm" } else { "Baseline" },
                esc_html(&before.model),
                if lang == Lang::Tr { "Üretim Hızı" } else { "Generation Speed" },
                esc_html(&fmt_metric_f64(&before.gen_tokens_per_sec, tps_unit, 1, lang)),
                if lang == Lang::Tr { "İlk Yanıt Süresi" } else { "First Token (TTFT)" },
                esc_html(&fmt_metric_u64(&before.ttft_ms, " ms", lang)),
                if lang == Lang::Tr { "Grafik Kullanımı" } else { "GPU Offload" },
                esc_html(&fmt_metric_f64(&before.gpu_offload_pct, "%", 0, lang)),
                if lang == Lang::Tr { "Disk Takası Artışı" } else { "Swap Delta" },
                esc_html(&fmt_bytes(before.swap_delta_bytes)),
            );
            if !before.response_preview.is_empty() {
                let _ = write!(
                    out,
                    "<div class=\"muted mt-8\">{}</div>",
                    esc_html(&before.response_preview)
                );
            }
            out.push_str("</div>");
        }
        (Some(before), Some(after)) => {
            let cmp = compare_benchmarks(before, after);
            let txt = if lang == Lang::Tr {
                &cmp.summary_tr
            } else {
                &cmp.summary_en
            };
            let _ = write!(
                out,
                "<div class=\"callout mt-8\"><strong>{}</strong><div class=\"kv-row\"><span>{}</span><strong class=\"tabular\">{} → {}</strong></div><div class=\"kv-row\"><span>{}</span><strong class=\"tabular\">{} → {}</strong></div><div class=\"kv-row\"><span>{}</span><strong class=\"tabular\">{} → {}</strong></div><div class=\"kv-row\"><span>{}</span><strong class=\"tabular\">{} → {}</strong></div>",
                esc_html(txt),
                if lang == Lang::Tr { "Üretim Hızı" } else { "Generation Speed" },
                esc_html(&fmt_metric_f64(&before.gen_tokens_per_sec, tps_unit, 1, lang)),
                esc_html(&fmt_metric_f64(&after.gen_tokens_per_sec, tps_unit, 1, lang)),
                if lang == Lang::Tr { "İlk Yanıt Süresi" } else { "First Token (TTFT)" },
                esc_html(&fmt_metric_u64(&before.ttft_ms, " ms", lang)),
                esc_html(&fmt_metric_u64(&after.ttft_ms, " ms", lang)),
                if lang == Lang::Tr { "Grafik Kullanımı" } else { "GPU Offload" },
                esc_html(&fmt_metric_f64(&before.gpu_offload_pct, "%", 0, lang)),
                esc_html(&fmt_metric_f64(&after.gpu_offload_pct, "%", 0, lang)),
                if lang == Lang::Tr { "Disk Takası Artışı" } else { "Swap Delta" },
                esc_html(&fmt_bytes(before.swap_delta_bytes)),
                esc_html(&fmt_bytes(after.swap_delta_bytes)),
            );
            if !after.response_preview.is_empty() {
                let _ = write!(
                    out,
                    "<div class=\"muted mt-8\">{}</div>",
                    esc_html(&after.response_preview)
                );
            }
            out.push_str("</div>");
        }
        (None, Some(after)) => {
            let _ = write!(
                out,
                "<div class=\"callout mt-8\"><strong>{}</strong>: {}</div>",
                esc_html(&after.model),
                esc_html(&fmt_metric_f64(
                    &after.gen_tokens_per_sec,
                    tps_unit,
                    1,
                    lang
                )),
            );
        }
    }
    if let Some(ref sav) = input.cloud_savings {
        let token_lbl = if lang == Lang::Tr { "token" } else { "tokens" };
        let _ = write!(
            out,
            "<div class=\"kv-row mt-8\"><span class=\"muted\">{}</span><strong class=\"tabular\">${:.2} ({} {token_lbl})</strong></div>",
            if lang == Lang::Tr { "Eşdeğer bulut API maliyeti" } else { "Est. cloud API equivalent" },
            sav.estimated_cloud_equivalent_usd,
            sav.total_local_tokens,
        );
    }
    out.push_str("</div></details>");
}

fn render_system(out: &mut String, input: &UiRenderInput) {
    let lang = input.lang;
    let p = &input.prefs;
    let launch_checked = input.snapshot.as_ref().is_some_and(|s| s.launch_at_login);
    let chk = |b: bool| if b { " checked" } else { "" };

    let _ = write!(
        out,
        "<header class=\"page-header\"><div><h1 class=\"page-title\">{}</h1><p class=\"page-sub\">{}</p></div><span class=\"badge b-norm tabular\">v{}</span></header>",
        esc_html(tr(lang, "tab_system")),
        esc_html(tr(lang, "sub_system")),
        esc_html(&input.app_version),
    );

    let _ = write!(
        out,
        "<div class=\"grid-2\"><article class=\"card\"><div class=\"card-title\"><span>{}</span></div><label class=\"kv-row\"><span>{}</span><input type=\"checkbox\" data-pref=\"launch_at_login\"{} /></label><label class=\"kv-row\"><span>{}</span><input type=\"checkbox\" data-pref=\"show_dock_icon\"{} /></label><label class=\"kv-row\"><span>{}</span><input type=\"checkbox\" data-pref=\"hide_system_procs\"{} /></label><label class=\"kv-row\"><span>{}</span><input type=\"checkbox\" data-pref=\"temp_unit_f\"{} /></label><div class=\"row-actions mt-16\"><button type=\"button\" class=\"btn btn-sm\" data-action=\"toggle-lang\">{}</button><button type=\"button\" class=\"btn btn-sm\" data-action=\"toggle-theme\">{}</button><button type=\"button\" class=\"btn btn-sm\" data-action=\"show-onboarding\">{}</button></div></article>",
        esc_html(tr(lang, "prefs_general")),
        if lang == Lang::Tr { "Oturum açılışında başlat" } else { "Launch at login" },
        chk(launch_checked),
        if lang == Lang::Tr { "Dock simgesini göster" } else { "Show Dock icon" },
        chk(p.show_dock_icon),
        if lang == Lang::Tr { "Sistem süreçlerini gizle" } else { "Hide macOS system processes" },
        chk(p.hide_system_procs),
        if lang == Lang::Tr { "Fahrenheit (°F) kullan" } else { "Use Fahrenheit (°F)" },
        chk(p.temp_unit_f),
        if lang == Lang::Tr { "Dil: Türkçe" } else { "Language: English" },
        if lang == Lang::Tr { "Tema Değiştir" } else { "Switch Theme" },
        esc_html(tr(lang, "btn_show_onboarding")),
    );

    let _ = write!(
        out,
        "<article class=\"card\"><div class=\"card-title\"><span>{}</span></div><label class=\"kv-row\"><span>{}</span><input type=\"checkbox\" data-pref=\"bar_show_ram\"{} /></label><label class=\"kv-row\"><span>{}</span><input type=\"checkbox\" data-pref=\"bar_show_temp\"{} /></label><label class=\"kv-row\"><span>{}</span><input type=\"checkbox\" data-pref=\"bar_show_ai\"{} /></label></article></div>",
        esc_html(tr(lang, "prefs_menubar")),
        if lang == Lang::Tr { "Bellek yüzdesi (RAM %)" } else { "Memory percentage (RAM %)" },
        chk(p.bar_show_ram),
        if lang == Lang::Tr { "İşlemci sıcaklığı (°C)" } else { "CPU temperature (°C)" },
        chk(p.bar_show_temp),
        if lang == Lang::Tr { "Açık model durumu" } else { "Active AI status" },
        chk(p.bar_show_ai),
    );

    let _ = write!(
        out,
        "<div class=\"group-label\">{}</div>",
        if lang == Lang::Tr {
            "Yedekler ve Başlangıç"
        } else {
            "Backups & Startup"
        }
    );

    // Accordion 1: Centralized Backups & One-Click Rollback
    let backup_meta = if input.journal.is_empty() {
        if lang == Lang::Tr {
            "Tüm ayarlar ilk halinde".into()
        } else {
            "All settings at original state".into()
        }
    } else {
        format!(
            "{} {}",
            input.journal.len(),
            if lang == Lang::Tr {
                "aktif yedek"
            } else {
                "active backup(s)"
            }
        )
    };
    let _ = write!(
        out,
        "<details class=\"acc-group\" data-acc=\"sys-backups\"><summary class=\"acc-summary\"><span class=\"acc-title\">{}</span><span class=\"acc-meta tabular\">{}</span></summary><div class=\"acc-body\">",
        esc_html(tr(lang, "sys_backups_title")),
        esc_html(&backup_meta),
    );
    if input.journal.is_empty() {
        let _ = write!(
            out,
            "<p class=\"muted\">{}</p>",
            if lang == Lang::Tr {
                "Değiştirilmiş bir ayar yok. Her şey ilk halinde."
            } else {
                "No active EXIS setting changes — all settings are at their original state."
            }
        );
    } else {
        for entry in input.journal.iter().rev().take(8) {
            let diff_summary: String = if entry.diff.is_empty() {
                entry.tx_id.clone()
            } else {
                entry
                    .diff
                    .iter()
                    .take(3)
                    .map(|d| {
                        format!(
                            "{}: {}→{}",
                            d.key.trim_start_matches("OLLAMA_"),
                            d.old_value.as_deref().unwrap_or("-"),
                            d.new_value.as_deref().unwrap_or("-")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" · ")
            };
            let _ = write!(
                out,
                "<div class=\"kv-row\"><div class=\"row-main\"><strong>{}</strong><div class=\"muted tabular\">{}</div></div><button type=\"button\" class=\"btn btn-sm\" data-action=\"restore-tx-point\" data-arg=\"{}\">{}</button></div>",
                esc_html(&entry.summary),
                esc_html(&diff_summary),
                esc_html(&entry.tx_id),
                if lang == Lang::Tr { "Geri Al" } else { "Revert" }
            );
        }
    }
    if input.archived_journal_count > 0 {
        let _ = write!(
            out,
            "<div class=\"kv-row mt-8\"><span class=\"muted tabular\">{} {}</span><button type=\"button\" class=\"btn btn-sm\" data-action=\"prune-tx-history\">{}</button></div>",
            input.archived_journal_count,
            if lang == Lang::Tr { "eski kayıt arşivde" } else { "reverted record(s) archived" },
            if lang == Lang::Tr { "Arşivi Temizle" } else { "Clear Archive" }
        );
    }
    let _ = write!(
        out,
        "<div class=\"card-actions\"><button type=\"button\" class=\"btn btn-sm\" data-action=\"undo-last-tx\"{}>{}</button><button type=\"button\" class=\"btn btn-sm danger\" data-action=\"restore-all-tx\"{}>{}</button></div></div></details>",
        if input.journal.is_empty() { " disabled" } else { "" },
        esc_html(tr(lang, "btn_undo_last")),
        if input.journal.is_empty() { " disabled" } else { "" },
        esc_html(tr(lang, "btn_restore_all")),
    );

    // Accordion 2: Startup Items
    let agents_meta = format!(
        "{} {}",
        input.launch_agents.len(),
        if lang == Lang::Tr { "öğe" } else { "items" }
    );
    let _ = write!(
        out,
        "<details class=\"acc-group mt-8\" data-acc=\"sys-agents\"><summary class=\"acc-summary\"><span class=\"acc-title\">{}</span><span class=\"acc-meta tabular\">{}</span></summary><div class=\"acc-body\">",
        esc_html(tr(lang, "sys_agents_title")),
        esc_html(&agents_meta),
    );
    let _ = write!(
        out,
        "<div class=\"kv-row\"><span class=\"muted\">{}</span><button type=\"button\" class=\"btn btn-sm\" data-action=\"refresh-launch-agents\">{}</button></div>",
        if lang == Lang::Tr {
            "Yalnızca kullanıcıya ait başlangıç öğeleri listelenir. Sistem dosyalarına dokunulmaz."
        } else {
            "Lists only user LaunchAgents. macOS system files are never touched."
        },
        esc_html(tr(lang, "btn_refresh")),
    );
    if input.launch_agents.is_empty() {
        let _ = write!(
            out,
            "<p class=\"muted\">{}</p>",
            if lang == Lang::Tr {
                "Kayıtlı kullanıcı başlangıç öğesi bulunmadı."
            } else {
                "No user LaunchAgents found."
            }
        );
    } else {
        for item in &input.launch_agents {
            let st_cls = if item.disabled {
                "badge b-norm"
            } else {
                "badge b-ok"
            };
            let st_lbl = if item.disabled {
                if lang == Lang::Tr {
                    "Kapalı"
                } else {
                    "Disabled"
                }
            } else if lang == Lang::Tr {
                "Açık"
            } else {
                "Enabled"
            };
            let action_btn = if item.is_exis {
                String::new()
            } else if item.disabled {
                format!(
                    "<button type=\"button\" class=\"btn btn-sm\" data-action=\"toggle-launch-agent\" data-arg=\"enable|{}\">{}</button>",
                    esc_html(&item.plist_path),
                    if lang == Lang::Tr { "Aç" } else { "Enable" }
                )
            } else {
                format!(
                    "<button type=\"button\" class=\"btn btn-sm danger\" data-action=\"toggle-launch-agent\" data-arg=\"disable|{}\">{}</button>",
                    esc_html(&item.plist_path),
                    if lang == Lang::Tr { "Kapat" } else { "Disable" }
                )
            };
            let program_lbl = display_launch_program(&item.program, lang);
            let _ = write!(
                out,
                "<div class=\"kv-row\"><div class=\"row-main\"><strong>{}</strong><div class=\"muted\"><code class=\"path\">{}</code></div></div><div class=\"row-actions\"><span class=\"{st_cls}\">{st_lbl}</span>{action_btn}</div></div>",
                esc_html(&item.label),
                esc_html(&program_lbl),
            );
        }
    }
    out.push_str("</div></details>");
}

fn render_debug(out: &mut String, input: &UiRenderInput) {
    let lang = input.lang;
    let Some(snap) = input.snapshot.as_ref() else {
        let _ = write!(
            out,
            "<div class=\"state-card\"><p class=\"muted\">{}</p></div>",
            esc_html(tr(lang, "state_loading"))
        );
        return;
    };

    let _ = write!(
        out,
        "<header class=\"page-header\"><div><h1 class=\"page-title\">{}</h1><p class=\"page-sub\">{}</p></div><div class=\"row-actions\"><button type=\"button\" class=\"btn btn-sm\" data-action=\"open-activity-monitor\">{}</button><button type=\"button\" class=\"btn btn-sm\" data-action=\"refresh\">{}</button></div></header>",
        esc_html(tr(lang, "tab_debug")),
        esc_html(tr(lang, "sub_debug")),
        esc_html(tr(lang, "btn_activity_monitor")),
        esc_html(tr(lang, "btn_refresh")),
    );

    out.push_str("<article class=\"card\">");
    let _ = write!(
        out,
        "<div class=\"card-title\"><span>{}</span></div>",
        esc_html(tr(lang, "dbg_ports")),
    );
    for port in &snap.ports {
        let bcls = if port.open {
            "badge b-ok tabular"
        } else {
            "badge b-norm"
        };
        let blbl = if port.open {
            format!("{} ms", port.latency_ms)
        } else if lang == Lang::Tr {
            "Kapalı".into()
        } else {
            "Closed".into()
        };
        let _ = write!(
            out,
            "<div class=\"kv-row\"><span><strong>{}</strong> <span class=\"muted tabular\">(:{})</span></span><span class=\"{bcls}\">{blbl}</span></div>",
            esc_html(&port.name),
            port.port,
        );
    }
    out.push_str("</article>");

    let _ = write!(
        out,
        "<div class=\"group-label\">{}</div>",
        if lang == Lang::Tr {
            "Teknik Özet"
        } else {
            "Technical Summary"
        }
    );
    let _ = write!(
        out,
        "<details class=\"acc-group\" data-acc=\"dbg-report\"><summary class=\"acc-summary\"><span class=\"acc-title\">{}</span><span class=\"acc-meta\">{}</span></summary><div class=\"acc-body\"><div class=\"row-actions mt-8\"><button type=\"button\" class=\"btn btn-sm primary\" data-action=\"copy-report\">{}</button></div><pre class=\"report-pre tabular mt-8\">{}</pre></div></details>",
        esc_html(tr(lang, "dbg_report")),
        if lang == Lang::Tr { "Kopyalanabilir rapor" } else { "Copyable report" },
        esc_html(tr(lang, "btn_copy_report")),
        esc_html(&snap.debug_report),
    );
}
