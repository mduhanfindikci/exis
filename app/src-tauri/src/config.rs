use super::*;

// ==================== PERSISTENT CONFIG & FAN PRESETS ====================

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct FanPreset {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) mode: String, // "auto" | "fixed" | "sensor"
    pub(crate) fixed_rpm: u32,
    pub(crate) sensor_name: String,
    pub(crate) start_temp: f64,
    pub(crate) max_temp: f64,
    pub(crate) builtin: bool,
}

pub(crate) fn default_presets() -> Vec<FanPreset> {
    vec![
        FanPreset {
            id: "auto".into(),
            name: "Otomatik (macOS)".into(),
            mode: "auto".into(),
            fixed_rpm: 1000,
            sensor_name: "CPU Core Average".into(),
            start_temp: 55.0,
            max_temp: 82.0,
            builtin: true,
        },
        FanPreset {
            id: "quiet".into(),
            name: "Sessiz (1500 RPM)".into(),
            mode: "fixed".into(),
            fixed_rpm: 1500,
            sensor_name: "CPU Core Average".into(),
            start_temp: 55.0,
            max_temp: 82.0,
            builtin: true,
        },
        FanPreset {
            id: "ai_cool".into(),
            name: "Dengeli Eğri (52-78°C)".into(),
            mode: "sensor".into(),
            fixed_rpm: 3000,
            sensor_name: "CPU Core Average".into(),
            start_temp: 52.0,
            max_temp: 78.0,
            builtin: true,
        },
        FanPreset {
            id: "max".into(),
            name: "Tam Patlama (Maksimum)".into(),
            mode: "fixed".into(),
            fixed_rpm: 4900,
            sensor_name: "CPU Core Average".into(),
            start_temp: 50.0,
            max_temp: 75.0,
            builtin: true,
        },
    ]
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub(crate) struct AppConfig {
    pub(crate) lang: String,
    pub(crate) refresh_secs: u64,
    pub(crate) swap_alert_gb: f64,
    pub(crate) hide_system_procs: bool,
    pub(crate) use_fahrenheit: bool,
    pub(crate) precise_temp: bool,
    pub(crate) show_dock_icon: bool,
    pub(crate) bar_show_ram: bool,
    pub(crate) bar_show_temp: bool,
    pub(crate) bar_show_fan: bool,
    pub(crate) bar_show_ai: bool,
    // Fan control settings
    pub(crate) active_preset_id: String,
    pub(crate) auto_switch_mode: String,   // "off" | "ai" | "stress"
    pub(crate) thermal_guard_enabled: bool,
    pub(crate) thermal_guard_mode: String, // "soft" (95°C) | "balanced" (90°C) | "late" (98°C)
    pub(crate) ai_auto_cool: bool,         // legacy compatibility mirror
    pub(crate) stress_auto_cool: bool,     // legacy compatibility mirror
    pub(crate) ai_cool_preset_id: String,
    pub(crate) presets: Vec<FanPreset>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            lang: "tr".into(),
            refresh_secs: 3,
            swap_alert_gb: 1.5,
            hide_system_procs: true,
            use_fahrenheit: false,
            precise_temp: false,
            show_dock_icon: false,
            bar_show_ram: true,
            bar_show_temp: true,
            bar_show_fan: false,
            bar_show_ai: true,
            active_preset_id: "auto".into(),
            auto_switch_mode: String::new(),
            thermal_guard_enabled: true,
            thermal_guard_mode: "soft".into(),
            ai_auto_cool: false,
            stress_auto_cool: false,
            ai_cool_preset_id: "ai_cool".into(),
            presets: default_presets(),
        }
    }
}

pub(crate) fn detect_system_lang_from_str(raw: &str) -> Option<&'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("c") || trimmed.eq_ignore_ascii_case("posix") {
        return None;
    }
    let first_token = trimmed
        .lines()
        .map(|l| l.trim().trim_matches(|c| matches!(c, '(' | ')' | ',' | '"' | '\'')))
        .find(|l| !l.is_empty())?;
    let lower = first_token.to_ascii_lowercase();
    if lower == "tr" || lower.starts_with("tr_") || lower.starts_with("tr-") {
        Some("tr")
    } else if lower == "c" || lower == "posix" {
        None
    } else {
        Some("en")
    }
}

pub(crate) fn detect_system_lang() -> String {
    for key in ["LC_ALL", "LANG"] {
        if let Ok(val) = std::env::var(key) {
            if let Some(lang) = detect_system_lang_from_str(&val) {
                return lang.into();
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = Command::new("/usr/bin/defaults")
            .args(["read", "-g", "AppleLanguages"])
            .output()
        {
            if out.status.success() {
                let raw = String::from_utf8_lossy(&out.stdout);
                if let Some(lang) = detect_system_lang_from_str(&raw) {
                    return lang.into();
                }
            }
        }
    }
    "en".into()
}

impl AppConfig {
    pub(crate) fn path() -> PathBuf {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        PathBuf::from(home)
            .join(".config")
            .join("exis")
            .join("config.json")
    }

    pub(crate) fn legacy_path() -> PathBuf {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        PathBuf::from(home)
            .join(".config")
            .join("localai-guard")
            .join("config.json")
    }

    pub(crate) fn load() -> Self {
        let raw = fs::read_to_string(Self::path())
            .or_else(|_| fs::read_to_string(Self::legacy_path()));
        let mut cfg = match raw.ok().and_then(|s| serde_json::from_str::<AppConfig>(&s).ok()) {
            Some(parsed) => parsed,
            None => AppConfig {
                lang: detect_system_lang(),
                ..AppConfig::default()
            },
        };
        sanitize_config(&mut cfg);
        cfg
    }

    pub(crate) fn save(&self) -> Result<(), String> {
        use std::io::Write as _;
        use std::sync::atomic::{AtomicU64, Ordering};
        static SAVE_SEQ: AtomicU64 = AtomicU64::new(0);

        let p = Self::path();
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Yapılandırma dizini oluşturulamadı: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Yapılandırma serileştirilemedi: {e}"))?;
        let seq = SAVE_SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp = p.with_extension(format!("json.tmp.{}.{seq}", std::process::id()));
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            opts.mode(0o600);
        }
        let mut file = opts
            .open(&tmp)
            .map_err(|e| format!("Geçici yapılandırma dosyası oluşturulamadı: {e}"))?;
        if let Err(e) = file.write_all(json.as_bytes()).and_then(|_| file.sync_all()) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Yapılandırma diske yazılamadı: {e}"));
        }
        drop(file);
        fs::rename(&tmp, &p).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            format!("Yapılandırma dosyası atomik olarak güncellenemedi: {e}")
        })
    }
}

pub(crate) fn sanitize_config(cfg: &mut AppConfig) {
    cfg.lang = if cfg.lang.eq_ignore_ascii_case("en") { "en".into() } else { "tr".into() };
    cfg.refresh_secs = cfg.refresh_secs.clamp(2, 60);
    cfg.swap_alert_gb = if cfg.swap_alert_gb.is_finite() {
        cfg.swap_alert_gb.clamp(0.0, 64.0)
    } else {
        1.5
    };

    // Single-select auto-switch migration & allowlist
    cfg.auto_switch_mode = match cfg.auto_switch_mode.as_str() {
        "off" | "ai" | "stress" => cfg.auto_switch_mode.clone(),
        _ => {
            if cfg.stress_auto_cool {
                "stress".into()
            } else if cfg.ai_auto_cool {
                "ai".into()
            } else {
                "off".into()
            }
        }
    };
    cfg.ai_auto_cool = cfg.auto_switch_mode == "ai";
    cfg.stress_auto_cool = cfg.auto_switch_mode == "stress";

    // Thermal guard allowlist
    cfg.thermal_guard_mode = match cfg.thermal_guard_mode.as_str() {
        "soft" | "balanced" | "late" => cfg.thermal_guard_mode.clone(),
        _ => "soft".into(),
    };

    if cfg.presets.is_empty() {
        cfg.presets = default_presets();
    }
    cfg.presets.truncate(20);
    for p in &mut cfg.presets {
        p.mode = match p.mode.as_str() {
            "auto" | "fixed" | "sensor" => p.mode.clone(),
            _ => "auto".into(),
        };
        p.fixed_rpm = p.fixed_rpm.clamp(800, 10000);
        p.start_temp = if p.start_temp.is_finite() { p.start_temp.clamp(30.0, 80.0) } else { 52.0 };
        let min_max = (p.start_temp + 5.0).min(87.0);
        p.max_temp = if p.max_temp.is_finite() { p.max_temp.clamp(min_max, 87.0) } else { 78.0 };
        if p.name.trim().is_empty() {
            p.name = "Custom".into();
        } else if p.name.chars().count() > 48 {
            p.name = p.name.chars().take(48).collect();
        }
    }
    if !cfg.presets.iter().any(|p| p.id == "auto") {
        cfg.presets.insert(0, default_presets().remove(0));
    }
    if !cfg.presets.iter().any(|p| p.id == cfg.active_preset_id) {
        cfg.active_preset_id = "auto".into();
    }
    if !cfg.presets.iter().any(|p| p.id == cfg.ai_cool_preset_id && p.mode != "auto") {
        cfg.ai_cool_preset_id = cfg
            .presets
            .iter()
            .find(|p| p.mode != "auto")
            .map(|p| p.id.clone())
            .unwrap_or_else(|| "ai_cool".into());
    }
}
