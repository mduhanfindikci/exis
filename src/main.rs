use colored::Colorize;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};
use sysinfo::{Disks, System};
use tao::event::{Event, StartCause};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
#[cfg(target_os = "macos")]
use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{TrayIcon, TrayIconBuilder};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Lang {
    Tr,
    En,
}

impl Lang {
    fn from_code(s: &str) -> Self {
        if s.eq_ignore_ascii_case("tr") {
            Lang::Tr
        } else {
            Lang::En
        }
    }

    fn as_code(self) -> &'static str {
        match self {
            Lang::Tr => "tr",
            Lang::En => "en",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Config {
    lang: String,
    refresh_secs: u64,
    swap_alert_gb: f64,
    hide_system_procs: bool,
}

impl Default for Config {
    fn default() -> Self {
        let default_lang = std::env::var("LANG")
            .ok()
            .filter(|l| l.to_lowercase().starts_with("tr"))
            .map(|_| "tr".to_string())
            .unwrap_or_else(|| "en".to_string());
        Self {
            lang: default_lang,
            refresh_secs: 3,
            swap_alert_gb: 1.5,
            hide_system_procs: true,
        }
    }
}

impl Config {
    fn path() -> PathBuf {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        PathBuf::from(home)
            .join(".config")
            .join("localai-guard")
            .join("config.json")
    }

    fn load(args: &[String]) -> Self {
        let mut cfg = fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| serde_json::from_str::<Config>(&s).ok())
            .unwrap_or_default();

        if args.iter().any(|a| a == "--tr") {
            cfg.lang = "tr".to_string();
        } else if args.iter().any(|a| a == "--en") {
            cfg.lang = "en".to_string();
        }
        cfg
    }

    fn save(&self) {
        let p = Self::path();
        if let Some(parent) = p.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(p, json);
        }
    }

    fn lang(&self) -> Lang {
        Lang::from_code(&self.lang)
    }
}

#[derive(Deserialize, Default)]
struct OllamaPsResponse {
    #[serde(default)]
    models: Vec<OllamaModel>,
}

#[derive(Deserialize, Default, Debug, Clone)]
struct OllamaModel {
    #[serde(default)]
    name: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    size_vram: u64,
}

#[derive(Deserialize, Default)]
struct OllamaTagsResponse {
    #[serde(default)]
    models: Vec<InstalledModel>,
}

#[derive(Deserialize, Default, Debug, Clone)]
struct InstalledModel {
    #[serde(default)]
    name: String,
    #[serde(default)]
    size: u64,
}

#[derive(Deserialize, Default)]
struct OpenAiModelsResponse {
    #[serde(default)]
    data: Vec<OpenAiModel>,
}

#[derive(Deserialize, Default, Debug, Clone)]
struct OpenAiModel {
    #[serde(default)]
    id: String,
}

#[derive(Debug, Clone)]
struct ActiveEngine {
    name: String,
    detail: String,
    active_workload: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MemoryPressure {
    Normal,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ThermalState {
    Nominal,
    Warm,
    Throttling,
}

#[derive(Debug, Clone, Copy)]
enum HealthLevel {
    Safe,
    Caution,
    Critical,
}

#[derive(Debug, Clone)]
struct SystemSnapshot {
    chip_name: String,
    total_mem: u64,
    used_mem: u64,
    avail_mem: u64,
    used_swap: u64,
    total_swap: u64,
    ram_pct: f64,
    cpu_pct: f32,
    ssd_avail: u64,
    ssd_total: u64,
    mem_pressure: MemoryPressure,
    gpu_wired_limit_mb: u64,
    thermal: ThermalState,
    engines: Vec<ActiveEngine>,
    ollama_loaded: Vec<OllamaModel>,
    installed_models: Vec<InstalledModel>,
    top_procs: Vec<(String, u64)>,
    quittable_apps: Vec<(String, u64)>,
    health: HealthLevel,
}

#[derive(Debug)]
enum WorkerCmd {
    Refresh,
    UnloadModels,
    UpdateConfig(Config),
    QuitApp(String),
    AiPrepMode(Vec<String>),
    OllamaControl(&'static str),
}

#[derive(Debug)]
enum UiEvent {
    Snapshot(SystemSnapshot),
    Menu(MenuEvent),
}

struct TrayUi {
    config: Config,
    tray_icon: TrayIcon,
    header_item: MenuItem,
    ram_item: MenuItem,
    stats_item: MenuItem,
    hardware_item: MenuItem,
    engines_item: MenuItem,
    loaded_item: MenuItem,
    unload_item: MenuItem,
    unload_id: MenuId,

    // Quick Actions submenu
    actions_submenu: Submenu,
    ai_prep_item: MenuItem,
    ai_prep_id: MenuId,
    quit_app_items: Vec<MenuItem>,
    quit_app_ids: Vec<MenuId>,
    quit_app_names: Vec<String>,
    ollama_start_item: MenuItem,
    ollama_start_id: MenuId,
    ollama_restart_item: MenuItem,
    ollama_restart_id: MenuId,
    ollama_stop_item: MenuItem,
    ollama_stop_id: MenuId,
    copy_report_item: MenuItem,
    copy_report_id: MenuId,

    // Fit Advisor submenu
    fit_submenu: Submenu,
    universal_hdr: MenuItem,
    tier_items: Vec<MenuItem>,
    installed_hdr: MenuItem,
    installed_items: Vec<MenuItem>,
    installed_sig: Vec<String>,

    // Top consumers
    top_header: MenuItem,
    top_items: Vec<MenuItem>,
    status_item: MenuItem,

    // Settings submenu
    settings_submenu: Submenu,
    refresh_2_item: MenuItem,
    refresh_2_id: MenuId,
    refresh_5_item: MenuItem,
    refresh_5_id: MenuId,
    refresh_10_item: MenuItem,
    refresh_10_id: MenuId,
    swap_1_item: MenuItem,
    swap_1_id: MenuId,
    swap_15_item: MenuItem,
    swap_15_id: MenuId,
    swap_3_item: MenuItem,
    swap_3_id: MenuId,
    swap_off_item: MenuItem,
    swap_off_id: MenuId,
    hide_sys_item: MenuItem,
    hide_sys_id: MenuId,
    lang_toggle_item: MenuItem,
    lang_toggle_id: MenuId,
    autostart_item: MenuItem,
    autostart_id: MenuId,

    // Bottom actions
    refresh_item: MenuItem,
    refresh_id: MenuId,
    activity_item: MenuItem,
    activity_id: MenuId,
    quit_item: MenuItem,
    quit_id: MenuId,

    last_snap: Option<SystemSnapshot>,
}

impl TrayUi {
    fn sync_labels(&self) {
        let lang = self.config.lang();
        self.actions_submenu.set_text(match lang {
            Lang::Tr => "🚀 Hızlı Kontrol (RAM Aç / AI)",
            Lang::En => "🚀 Quick Actions (Free RAM / AI)",
        });
        self.ollama_start_item.set_text(match lang {
            Lang::Tr => "▶️ Ollama'yı Başlat",
            Lang::En => "▶️ Start Ollama",
        });
        self.ollama_restart_item.set_text(match lang {
            Lang::Tr => "🔁 Ollama'yı Yeniden Başlat",
            Lang::En => "🔁 Restart Ollama",
        });
        self.ollama_stop_item.set_text(match lang {
            Lang::Tr => "⏹️ Ollama'yı Durdur",
            Lang::En => "⏹️ Stop Ollama",
        });
        self.copy_report_item.set_text(match lang {
            Lang::Tr => "📋 Sistem & AI Raporunu Kopyala",
            Lang::En => "📋 Copy System & AI Report",
        });

        self.fit_submenu.set_text(match lang {
            Lang::Tr => "🧠 Ne Sığar? (Model Rehberi)",
            Lang::En => "🧠 Model Fit Advisor",
        });
        self.universal_hdr.set_text(match lang {
            Lang::Tr => "Genel Boyut Rehberi (Q4):",
            Lang::En => "Universal Size Guide (Q4):",
        });
        self.installed_hdr.set_text(match lang {
            Lang::Tr => "Kurulu Ollama Modelleri:",
            Lang::En => "Installed Ollama Models:",
        });
        self.top_header.set_text(match (lang, self.config.hide_system_procs) {
            (Lang::Tr, true) => "En Ağır Uygulamalar (Sistem Gizli):",
            (Lang::Tr, false) => "En Çok RAM Kullananlar:",
            (Lang::En, true) => "Top User Apps (System Hidden):",
            (Lang::En, false) => "Top RAM Consumers:",
        });

        self.settings_submenu.set_text(match lang {
            Lang::Tr => "⚙️ Ayarlar",
            Lang::En => "⚙️ Settings",
        });

        let mark = |cond: bool| if cond { "✓ " } else { "   " };
        self.refresh_2_item.set_text(format!(
            "{}{}",
            mark(self.config.refresh_secs <= 3),
            match lang {
                Lang::Tr => "Yenileme: 2 sn (Canlı)",
                Lang::En => "Refresh: 2s (Live)",
            }
        ));
        self.refresh_5_item.set_text(format!(
            "{}{}",
            mark(self.config.refresh_secs == 5),
            match lang {
                Lang::Tr => "Yenileme: 5 sn (Dengeli)",
                Lang::En => "Refresh: 5s (Balanced)",
            }
        ));
        self.refresh_10_item.set_text(format!(
            "{}{}",
            mark(self.config.refresh_secs >= 10),
            match lang {
                Lang::Tr => "Yenileme: 10 sn (Pil Dostu)",
                Lang::En => "Refresh: 10s (Eco)",
            }
        ));

        self.swap_1_item.set_text(format!(
            "{}{}",
            mark((self.config.swap_alert_gb - 1.0).abs() < 0.05),
            match lang {
                Lang::Tr => "Swap Alarmı: 1.0 GB",
                Lang::En => "Swap Alert: 1.0 GB",
            }
        ));
        self.swap_15_item.set_text(format!(
            "{}{}",
            mark((self.config.swap_alert_gb - 1.5).abs() < 0.05),
            match lang {
                Lang::Tr => "Swap Alarmı: 1.5 GB",
                Lang::En => "Swap Alert: 1.5 GB",
            }
        ));
        self.swap_3_item.set_text(format!(
            "{}{}",
            mark((self.config.swap_alert_gb - 3.0).abs() < 0.05),
            match lang {
                Lang::Tr => "Swap Alarmı: 3.0 GB",
                Lang::En => "Swap Alert: 3.0 GB",
            }
        ));
        self.swap_off_item.set_text(format!(
            "{}{}",
            mark(self.config.swap_alert_gb <= 0.0),
            match lang {
                Lang::Tr => "Swap Alarmı: Kapalı",
                Lang::En => "Swap Alert: Off",
            }
        ));

        self.hide_sys_item.set_text(format!(
            "{}{}",
            mark(self.config.hide_system_procs),
            match lang {
                Lang::Tr => "Sistem Süreçlerini Gizle",
                Lang::En => "Hide macOS System Processes",
            }
        ));

        self.lang_toggle_item.set_text(match lang {
            Lang::Tr => "🌐 Dil: Türkçe (English'e geç)",
            Lang::En => "🌐 Language: English (Switch to Türkçe)",
        });

        let auto_on = is_launch_agent_enabled();
        self.autostart_item.set_text(format!(
            "{}{}",
            mark(auto_on),
            match lang {
                Lang::Tr => "Mac Açılışında Başlat",
                Lang::En => "Launch at Login",
            }
        ));

        self.refresh_item.set_text(match lang {
            Lang::Tr => "🔄 Şimdi Yenile",
            Lang::En => "🔄 Refresh Now",
        });
        self.activity_item.set_text(match lang {
            Lang::Tr => "📊 Etkinlik Monitörü",
            Lang::En => "📊 Activity Monitor",
        });
        self.quit_item.set_text(match lang {
            Lang::Tr => "Çıkış",
            Lang::En => "Quit",
        });
    }

    fn update(&mut self, snap: SystemSnapshot) {
        let lang = self.config.lang();
        let dot = match snap.health {
            HealthLevel::Safe => "🟢",
            HealthLevel::Caution => "🟡",
            HealthLevel::Critical => "🔴",
        };

        let active_ai_count = snap.engines.iter().filter(|e| e.active_workload).count();
        let ai_badge = if active_ai_count > 0 {
            format!(" · {} AI", active_ai_count)
        } else {
            String::new()
        };

        let title = format!("{} {:.0}%{}", dot, snap.ram_pct, ai_badge);
        self.tray_icon.set_title(Some(&title));

        self.header_item.set_text(format!(
            "⚡ LocalAI Guard v0.5 · {}",
            truncate_name(&snap.chip_name, 16)
        ));

        let bar = progress_bar_compact(snap.ram_pct, 8);
        let pressure_str = match (snap.mem_pressure, lang) {
            (MemoryPressure::Normal, Lang::Tr) => "Normal",
            (MemoryPressure::Warning, Lang::Tr) => "Uyarı",
            (MemoryPressure::Critical, Lang::Tr) => "Kritik",
            (MemoryPressure::Normal, Lang::En) => "Normal",
            (MemoryPressure::Warning, Lang::En) => "Warn",
            (MemoryPressure::Critical, Lang::En) => "Crit",
        };
        self.ram_item.set_text(format!(
            "RAM {} {:.0}% ({}/{}) · {}",
            bar,
            snap.ram_pct,
            format_bytes_short(snap.used_mem),
            format_bytes_short(snap.total_mem),
            pressure_str
        ));

        let free_label = match lang {
            Lang::Tr => "Boş",
            Lang::En => "Free",
        };
        self.stats_item.set_text(format!(
            "{}: {} · Swap: {} · CPU: {:.0}%",
            free_label,
            format_bytes_short(snap.avail_mem),
            format_bytes_short(snap.used_swap),
            snap.cpu_pct
        ));

        let vram_str = if snap.gpu_wired_limit_mb > 0 {
            format!("{:.0} GB", snap.gpu_wired_limit_mb as f64 / 1024.0)
        } else {
            let def_gb = (snap.total_mem as f64 / (1024.0 * 1024.0 * 1024.0)) * 0.75;
            format!("~{:.0} GB", def_gb)
        };
        let therm_str = match (snap.thermal, lang) {
            (ThermalState::Nominal, Lang::Tr) => "Serin",
            (ThermalState::Warm, Lang::Tr) => "Ilık",
            (ThermalState::Throttling, Lang::Tr) => "Kısıyor!",
            (ThermalState::Nominal, Lang::En) => "Cool",
            (ThermalState::Warm, Lang::En) => "Warm",
            (ThermalState::Throttling, Lang::En) => "Throttled!",
        };
        self.hardware_item.set_text(format!(
            "SSD: {} · GPU Max: {} · {}",
            format_bytes_short(snap.ssd_avail),
            vram_str,
            therm_str
        ));

        if snap.engines.is_empty() {
            self.engines_item.set_text(match lang {
                Lang::Tr => "AI Motorları: Aktif yok",
                Lang::En => "AI Engines: None active",
            });
            self.loaded_item.set_text(match lang {
                Lang::Tr => "Aktif Model: Yok",
                Lang::En => "Loaded Model: None",
            });
        } else {
            let names: Vec<String> = snap.engines.iter().map(|e| e.name.clone()).collect();
            self.engines_item
                .set_text(format!("AI: {}", truncate_name(&names.join(" · "), 30)));

            let details: Vec<String> = snap
                .engines
                .iter()
                .filter(|e| !e.detail.is_empty())
                .map(|e| format!("{}: {}", e.name, e.detail))
                .collect();

            if details.is_empty() {
                self.loaded_item.set_text(match lang {
                    Lang::Tr => "Aktif Model: Beklemede",
                    Lang::En => "Loaded Model: Idle",
                });
            } else {
                self.loaded_item
                    .set_text(truncate_name(&details.join(" | "), 36));
            }
        }

        if snap.ollama_loaded.is_empty() {
            self.unload_item.set_text(match lang {
                Lang::Tr => "⚡ RAM'den Boşalt (yüklü yok)",
                Lang::En => "⚡ Unload Ollama RAM (none)",
            });
            self.unload_item.set_enabled(false);
        } else {
            let total_loaded: u64 = snap.ollama_loaded.iter().map(|m| m.size).sum();
            self.unload_item.set_text(match lang {
                Lang::Tr => format!(
                    "⚡ RAM'den Boşalt (~{} açılır)",
                    format_bytes_short(total_loaded)
                ),
                Lang::En => format!(
                    "⚡ Unload Ollama (~{} freed)",
                    format_bytes_short(total_loaded)
                ),
            });
            self.unload_item.set_enabled(true);
        }

        // Quick Actions: AI Prep Mode + Top 3 Quittable User Apps
        let prep_total: u64 = snap.quittable_apps.iter().take(3).map(|(_, m)| *m).sum();
        if snap.quittable_apps.is_empty() {
            self.ai_prep_item.set_text(match lang {
                Lang::Tr => "🧹 AI Hazırlık Modu (kapatılacak ağır uygulama yok)",
                Lang::En => "🧹 AI Prep Mode (no heavy apps to quit)",
            });
            self.ai_prep_item.set_enabled(false);
        } else {
            self.ai_prep_item.set_text(match lang {
                Lang::Tr => format!(
                    "🧹 AI Hazırlık Modu (İlk {} uygulamayı kapat · ~{} aç)",
                    snap.quittable_apps.len().min(3),
                    format_bytes_short(prep_total)
                ),
                Lang::En => format!(
                    "🧹 AI Prep Mode (Quit top {} apps · free ~{})",
                    snap.quittable_apps.len().min(3),
                    format_bytes_short(prep_total)
                ),
            });
            self.ai_prep_item.set_enabled(true);
        }

        self.quit_app_names.clear();
        for (i, item) in self.quit_app_items.iter().enumerate() {
            if let Some((name, mem)) = snap.quittable_apps.get(i) {
                self.quit_app_names.push(name.clone());
                item.set_text(match lang {
                    Lang::Tr => format!("✕ {} Kapat ({})", name, format_bytes_short(*mem)),
                    Lang::En => format!("✕ Quit {} ({})", name, format_bytes_short(*mem)),
                });
                item.set_enabled(true);
            } else {
                self.quit_app_names.push(String::new());
                item.set_text(match lang {
                    Lang::Tr => "  (boş)",
                    Lang::En => "  (none)",
                });
                item.set_enabled(false);
            }
        }

        // Universal RAM Fit Guide (calibrated for Apple Silicon memory compression)
        let loaded_mem: u64 = snap.ollama_loaded.iter().map(|x| x.size).sum();
        let effective_free_gb =
            snap.avail_mem.saturating_add(loaded_mem) as f64 / (1024.0 * 1024.0 * 1024.0);

        let tiers: [(&str, f64); 4] = [
            ("3B–4B (Q4 ~2.8 GB)", 2.8),
            ("7B–8B (Q4 ~5.5 GB)", 5.5),
            ("12B–14B (Q4 ~9.0 GB)", 9.0),
            ("24B–32B (Q4 ~19 GB)", 19.0),
        ];

        for (i, item) in self.tier_items.iter().enumerate() {
            if let Some((label, req_gb)) = tiers.get(i) {
                let (icon, verdict) = fit_verdict(effective_free_gb, *req_gb, lang);
                item.set_text(format!("{} {} — {}", icon, label, verdict));
            }
        }

        // Dynamic installed models list (no ugly "—" dashes!)
        let new_sig: Vec<String> = snap
            .installed_models
            .iter()
            .map(|m| m.name.clone())
            .collect();

        if new_sig != self.installed_sig || self.installed_items.is_empty() {
            for old_item in self.installed_items.drain(..) {
                let _ = self.fit_submenu.remove(&old_item);
            }
            if snap.installed_models.is_empty() {
                let empty_item = MenuItem::new(
                    match lang {
                        Lang::Tr => "Kurulu Ollama modeli yok",
                        Lang::En => "No Ollama models installed",
                    },
                    false,
                    None,
                );
                let _ = self.fit_submenu.append(&empty_item);
                self.installed_items.push(empty_item);
            } else {
                for m in &snap.installed_models {
                    let req_gb = (m.size as f64 / (1024.0 * 1024.0 * 1024.0)) * 1.15;
                    let (icon, verdict) = fit_verdict(effective_free_gb, req_gb, lang);
                    let item = MenuItem::new(
                        format!(
                            "{} {} ({}) — {}",
                            icon,
                            truncate_name(&m.name, 18),
                            format_bytes_short(m.size),
                            verdict
                        ),
                        true,
                        None,
                    );
                    let _ = self.fit_submenu.append(&item);
                    self.installed_items.push(item);
                }
            }
            self.installed_sig = new_sig;
        } else if !snap.installed_models.is_empty() {
            for (item, m) in self.installed_items.iter().zip(snap.installed_models.iter()) {
                let req_gb = (m.size as f64 / (1024.0 * 1024.0 * 1024.0)) * 1.15;
                let (icon, verdict) = fit_verdict(effective_free_gb, req_gb, lang);
                item.set_text(format!(
                    "{} {} ({}) — {}",
                    icon,
                    truncate_name(&m.name, 18),
                    format_bytes_short(m.size),
                    verdict
                ));
            }
        } else if let Some(first) = self.installed_items.first() {
            first.set_text(match lang {
                Lang::Tr => "Kurulu Ollama modeli yok",
                Lang::En => "No Ollama models installed",
            });
        }

        for (i, item) in self.top_items.iter().enumerate() {
            if let Some((name, mem)) = snap.top_procs.get(i) {
                item.set_text(format!(
                    "{}. {} — {}",
                    i + 1,
                    truncate_name(name, 22),
                    format_bytes_short(*mem)
                ));
            } else {
                item.set_text(" ");
            }
        }

        let status_text = match (snap.health, lang) {
            (HealthLevel::Safe, Lang::Tr) => "🟢 RAHAT · Yerel AI için uygun",
            (HealthLevel::Caution, Lang::Tr) => "🟡 DİKKAT · Bellek yoğunlaşıyor",
            (HealthLevel::Critical, Lang::Tr) => "🔴 KRİTİK · Yüksek RAM/Swap!",
            (HealthLevel::Safe, Lang::En) => "🟢 SAFE · Ready for Local AI",
            (HealthLevel::Caution, Lang::En) => "🟡 CAUTION · Memory rising",
            (HealthLevel::Critical, Lang::En) => "🔴 CRITICAL · High RAM/Swap!",
        };
        self.status_item.set_text(status_text);
        self.last_snap = Some(snap);
    }
}

fn fit_verdict(free_gb: f64, need_gb: f64, lang: Lang) -> (&'static str, &'static str) {
    if free_gb >= need_gb + 0.8 {
        (
            "✅",
            match lang {
                Lang::Tr => "Rahat",
                Lang::En => "Fits",
            },
        )
    } else if free_gb + 2.0 >= need_gb {
        (
            "⚠️",
            match lang {
                Lang::Tr => "Swap riski",
                Lang::En => "Swap risk",
            },
        )
    } else {
        (
            "❌",
            match lang {
                Lang::Tr => "Yetersiz",
                Lang::En => "Low RAM",
            },
        )
    }
}

fn progress_bar_compact(pct: f64, width: usize) -> String {
    let clamped = pct.clamp(0.0, 100.0);
    let filled = ((clamped / 100.0) * width as f64).round() as usize;
    let empty = width.saturating_sub(filled);
    format!("{}{}", "●".repeat(filled), "○".repeat(empty))
}

fn progress_bar_cli(pct: f64, width: usize) -> String {
    let clamped = pct.clamp(0.0, 100.0);
    let filled = ((clamped / 100.0) * width as f64).round() as usize;
    let empty = width.saturating_sub(filled);
    format!("[{}{}]", "█".repeat(filled), "░".repeat(empty))
}

fn format_bytes_short(bytes: u64) -> String {
    let gb = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    if gb >= 1.0 {
        format!("{:.1} GB", gb)
    } else {
        let mb = bytes as f64 / (1024.0 * 1024.0);
        format!("{:.0} MB", mb)
    }
}

fn truncate_name(s: &str, max_chars: usize) -> String {
    if s.chars().count() > max_chars {
        let mut t: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        t.push('…');
        t
    } else {
        s.to_string()
    }
}

fn is_always_hidden(raw_lower: &str) -> bool {
    raw_lower.contains("gemini") || raw_lower.contains("localai-guard")
}

fn is_macos_system_process(raw: &str) -> bool {
    let l = raw.to_lowercase();
    if l.starts_with("com.apple.") {
        return true;
    }
    const SYS_PREFIXES: &[&str] = &[
        "mtlcompilerservice",
        "applespell",
        "mdworker",
        "mds",
        "windowserver",
        "spotlight",
        "kernel_task",
        "launchd",
        "loginwindow",
        "coreaudiod",
        "bluetoothd",
        "cloudd",
        "nsurlsessiond",
        "cfprefsd",
        "trustd",
        "distnoted",
        "logd",
        "runningboardd",
        "coreservicesd",
        "iconservices",
        "bird",
        "photolibraryd",
        "mediaanalysisd",
        "assistantd",
        "siri",
        "controlcenter",
        "dock",
        "systemuiserver",
        "usernoted",
        "fileproviderd",
        "rapportd",
        "sharingd",
        "locationd",
        "apfsd",
        "fseventsd",
        "timed",
        "notifyd",
        "powerd",
        "thermald",
        "universalcontrol",
        "biomed",
        "biomeagent",
        "deleted",
        "wallpaper",
        "corespotlightd",
        "screencaptureui",
        "accessibility",
        "autofill",
        "intelligenceplatformd",
        "triald",
        "contextstored",
        "routined",
        "suggestd",
        "knowledge-agent",
    ];
    SYS_PREFIXES.iter().any(|p| l.starts_with(p))
}

fn group_process_name(raw: &str) -> String {
    if raw.starts_with("Google Chrome") {
        return "Google Chrome".to_string();
    }
    if raw.starts_with("Code Helper") || raw.starts_with("Visual Studio Code") || raw == "Electron" {
        return "Visual Studio Code".to_string();
    }
    if raw.starts_with("com.apple.WebKit") || raw.starts_with("Safari") {
        return "Safari".to_string();
    }
    if raw.eq_ignore_ascii_case("ollama") || raw.starts_with("Ollama") {
        return "Ollama".to_string();
    }
    if raw.starts_with("LM Studio") {
        return "LM Studio".to_string();
    }
    if raw.starts_with("Slack") {
        return "Slack".to_string();
    }
    if raw.starts_with("Discord") {
        return "Discord".to_string();
    }
    if raw.starts_with("Spotify") {
        return "Spotify".to_string();
    }
    if raw.starts_with("Arc") && (raw == "Arc" || raw.starts_with("Arc Helper")) {
        return "Arc".to_string();
    }
    if raw.starts_with("Brave Browser") {
        return "Brave Browser".to_string();
    }
    if raw.starts_with("Firefox") || raw.starts_with("plugin-container") {
        return "Firefox".to_string();
    }
    if raw.starts_with("Cursor") {
        return "Cursor".to_string();
    }
    if raw.starts_with("Telegram") {
        return "Telegram".to_string();
    }
    if raw.starts_with("WhatsApp") {
        return "WhatsApp".to_string();
    }
    if raw.contains(" Helper") {
        if let Some(base) = raw.split(" Helper").next() {
            let trimmed = base.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }
    raw.to_string()
}

fn is_safe_quittable_app(name: &str) -> bool {
    const SAFE_APPS: &[&str] = &[
        "Google Chrome",
        "Safari",
        "Arc",
        "Brave Browser",
        "Firefox",
        "Slack",
        "Discord",
        "Spotify",
        "Telegram",
        "WhatsApp",
        "Visual Studio Code",
        "Cursor",
        "Notion",
        "Figma",
        "Microsoft Teams",
        "Zoom",
        "Mail",
        "Messages",
        "Music",
        "Photos",
        "Preview",
    ];
    SAFE_APPS.iter().any(|a| a.eq_ignore_ascii_case(name))
}

fn read_memory_pressure() -> MemoryPressure {
    let out = Command::new("sysctl")
        .args(["-n", "kern.memorystatus_vm_pressure_level"])
        .output();
    if let Ok(o) = out {
        let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
        return match s.as_str() {
            "4" => MemoryPressure::Critical,
            "2" => MemoryPressure::Warning,
            _ => MemoryPressure::Normal,
        };
    }
    MemoryPressure::Normal
}

fn read_gpu_wired_limit_mb() -> u64 {
    let out = Command::new("sysctl")
        .args(["-n", "iogpu.wired_limit_mb"])
        .output();
    if let Ok(o) = out {
        return String::from_utf8_lossy(&o.stdout)
            .trim()
            .parse::<u64>()
            .unwrap_or(0);
    }
    0
}

fn read_thermal_state() -> ThermalState {
    let out = Command::new("pmset").args(["-g", "therm"]).output();
    if let Ok(o) = out {
        let s = String::from_utf8_lossy(&o.stdout);
        for line in s.lines() {
            if line.contains("CPU_Speed_Limit") {
                if let Some(val) = line.split('=').nth(1) {
                    if let Ok(pct) = val.trim().parse::<u32>() {
                        if pct < 85 {
                            return ThermalState::Throttling;
                        } else if pct < 100 {
                            return ThermalState::Warm;
                        }
                    }
                }
            }
        }
    }
    ThermalState::Nominal
}

fn fetch_ollama_models() -> Result<Vec<OllamaModel>, String> {
    let resp = ureq::get("http://127.0.0.1:11434/api/ps")
        .timeout(Duration::from_millis(250))
        .call()
        .map_err(|e| e.to_string())?;
    let body = resp.into_string().map_err(|e| e.to_string())?;
    let parsed: OllamaPsResponse = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    Ok(parsed.models)
}

fn fetch_installed_models() -> Vec<InstalledModel> {
    let Ok(resp) = ureq::get("http://127.0.0.1:11434/api/tags")
        .timeout(Duration::from_millis(250))
        .call()
    else {
        return Vec::new();
    };
    let Ok(body) = resp.into_string() else {
        return Vec::new();
    };
    let Ok(mut parsed) = serde_json::from_str::<OllamaTagsResponse>(&body) else {
        return Vec::new();
    };
    parsed.models.sort_by(|a, b| b.size.cmp(&a.size));
    parsed.models.truncate(6);
    parsed.models
}

fn fetch_lm_studio_models() -> Option<Vec<String>> {
    let resp = ureq::get("http://127.0.0.1:1234/v1/models")
        .timeout(Duration::from_millis(200))
        .call()
        .ok()?;
    let body = resp.into_string().ok()?;
    let parsed: OpenAiModelsResponse = serde_json::from_str(&body).ok()?;
    Some(parsed.data.into_iter().map(|m| m.id).collect())
}

fn check_comfyui_port() -> bool {
    ureq::get("http://127.0.0.1:8188/system_stats")
        .timeout(Duration::from_millis(200))
        .call()
        .is_ok()
}

fn unload_all_ollama_models() -> usize {
    let Ok(models) = fetch_ollama_models() else {
        return 0;
    };
    let mut count = 0;
    for m in models {
        let payload = serde_json::json!({
            "model": m.name,
            "keep_alive": 0
        })
        .to_string();

        if ureq::post("http://127.0.0.1:11434/api/generate")
            .set("Content-Type", "application/json")
            .timeout(Duration::from_secs(3))
            .send_string(&payload)
            .is_ok()
        {
            count += 1;
        }
    }
    count
}

fn quit_app_gracefully(app_name: &str) {
    let safe_name = app_name.replace('"', "");
    let script = format!("tell application \"{}\" to quit", safe_name);
    let _ = Command::new("osascript").args(["-e", &script]).spawn();
}

fn copy_to_clipboard(text: &str) {
    if let Ok(mut child) = Command::new("pbcopy").stdin(Stdio::piped()).spawn() {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        let _ = child.wait();
    }
}

fn send_macos_notification(title: &str, message: &str) {
    let safe_title = title.replace('"', "'");
    let safe_msg = message.replace('"', "'");
    let script = format!(
        "display notification \"{}\" with title \"{}\"",
        safe_msg, safe_title
    );
    let _ = Command::new("osascript").args(["-e", &script]).spawn();
}

fn launch_agent_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home)
        .join("Library")
        .join("LaunchAgents")
        .join("com.mduhanfindikci.localai-guard.plist")
}

fn is_launch_agent_enabled() -> bool {
    launch_agent_path().exists()
}

fn toggle_launch_agent(enable: bool) {
    let plist = launch_agent_path();
    let uid = Command::new("id")
        .arg("-u")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|| "501".to_string());
    let domain = format!("gui/{}", uid);

    let _ = Command::new("launchctl")
        .args(["bootout", &domain, &plist.to_string_lossy()])
        .output();

    if !enable {
        let _ = fs::remove_file(&plist);
        return;
    }

    let app_bin = PathBuf::from("/Applications/LocalAI Guard.app/Contents/MacOS/localai-guard");
    let exe_path = if app_bin.exists() {
        app_bin
    } else {
        std::env::current_exe().unwrap_or(app_bin)
    };

    if let Some(parent) = plist.parent() {
        let _ = fs::create_dir_all(parent);
    }

    let content = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>com.mduhanfindikci.localai-guard</string>
    <key>ProgramArguments</key>
    <array>
        <string>{}</string>
        <string>--bar</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
</dict>
</plist>
"#,
        exe_path.to_string_lossy()
    );
    let _ = fs::write(&plist, content);
}

fn format_diagnostic_report(snap: &SystemSnapshot) -> String {
    let engines = if snap.engines.is_empty() {
        "None".to_string()
    } else {
        snap.engines
            .iter()
            .map(|e| {
                if e.detail.is_empty() {
                    e.name.clone()
                } else {
                    format!("{} ({})", e.name, e.detail)
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let vram = if snap.gpu_wired_limit_mb > 0 {
        format!("{:.1} GB (custom)", snap.gpu_wired_limit_mb as f64 / 1024.0)
    } else {
        format!(
            "~{:.1} GB (default 75%)",
            (snap.total_mem as f64 / (1024.0 * 1024.0 * 1024.0)) * 0.75
        )
    };
    format!(
        "LocalAI Guard v0.5 Report\nChip: {}\nRAM: {} / {} ({:.1}%) | Free: {} | Pressure: {:?}\nSwap: {} / {} | CPU: {:.0}% | Thermal: {:?}\nSSD Free: {} / {} | GPU Wired Limit: {}\nActive AI Engines: {}",
        snap.chip_name,
        format_bytes_short(snap.used_mem),
        format_bytes_short(snap.total_mem),
        snap.ram_pct,
        format_bytes_short(snap.avail_mem),
        snap.mem_pressure,
        format_bytes_short(snap.used_swap),
        format_bytes_short(snap.total_swap),
        snap.cpu_pct,
        snap.thermal,
        format_bytes_short(snap.ssd_avail),
        format_bytes_short(snap.ssd_total),
        vram,
        engines
    )
}

fn collect_snapshot(sys: &mut System, disks: &mut Disks, cfg: &Config) -> SystemSnapshot {
    sys.refresh_all();
    disks.refresh(true);

    let total_mem = sys.total_memory();
    let used_mem = sys.used_memory();
    let avail_mem = sys.available_memory();
    let used_swap = sys.used_swap();
    let total_swap = sys.total_swap();
    let cpu_pct = sys.global_cpu_usage();
    let mem_pressure = read_memory_pressure();
    let gpu_wired_limit_mb = read_gpu_wired_limit_mb();
    let thermal = read_thermal_state();

    let chip_name = sys
        .cpus()
        .first()
        .map(|c| c.brand().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "macOS".to_string());

    let (mut ssd_avail, mut ssd_total) = (0u64, 0u64);
    for disk in disks.list() {
        if disk.mount_point() == Path::new("/") {
            ssd_avail = disk.available_space();
            ssd_total = disk.total_space();
            break;
        }
    }

    let ram_pct = if total_mem > 0 {
        (used_mem as f64 / total_mem as f64) * 100.0
    } else {
        0.0
    };
    let swap_gb = used_swap as f64 / (1024.0 * 1024.0 * 1024.0);

    let mut proc_totals: HashMap<String, u64> = HashMap::new();
    let mut quittable_totals: HashMap<String, u64> = HashMap::new();
    let mut lm_studio_proc = false;
    let mut llama_cpp_mem = 0u64;
    let mut mlx_mem = 0u64;
    let mut jan_mem = 0u64;
    let mut comfy_mem = 0u64;

    for process in sys.processes().values() {
        let raw_name = process.name().to_string_lossy().into_owned();
        let lower_name = raw_name.to_lowercase();
        let mem = process.memory();

        if lower_name.contains("lm studio") || lower_name == "lms" {
            lm_studio_proc = true;
        }
        if lower_name.contains("llama-server")
            || lower_name.contains("llama-cli")
            || lower_name.contains("llama.cpp")
        {
            llama_cpp_mem += mem;
        }
        if lower_name == "jan" || lower_name.contains("cortex") {
            jan_mem += mem;
        }

        let cmd_str = process
            .cmd()
            .iter()
            .map(|a| a.to_string_lossy())
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();

        if cmd_str.contains("mlx_lm") || cmd_str.contains("mlx.server") || lower_name.contains("mlx_lm") {
            mlx_mem += mem;
        }
        if cmd_str.contains("comfyui") {
            comfy_mem += mem;
        }

        if is_always_hidden(&lower_name) {
            continue;
        }

        let grouped = group_process_name(&raw_name);
        if is_safe_quittable_app(&grouped) {
            *quittable_totals.entry(grouped.clone()).or_insert(0) += mem;
        }

        if cfg.hide_system_procs && !is_safe_quittable_app(&grouped) && is_macos_system_process(&raw_name) {
            continue;
        }
        *proc_totals.entry(grouped).or_insert(0) += mem;
    }

    let mut engines = Vec::new();
    let mut ollama_loaded = Vec::new();

    if let Ok(models) = fetch_ollama_models() {
        let active = !models.is_empty();
        let detail = if active {
            models
                .iter()
                .map(|m| format!("{} ({})", m.name, format_bytes_short(m.size)))
                .collect::<Vec<_>>()
                .join(", ")
        } else {
            String::new()
        };
        ollama_loaded = models;
        engines.push(ActiveEngine {
            name: "Ollama".to_string(),
            detail,
            active_workload: active,
        });
    }

    if let Some(lm_models) = fetch_lm_studio_models() {
        let active = !lm_models.is_empty();
        let detail = if active {
            lm_models.iter().take(2).cloned().collect::<Vec<_>>().join(", ")
        } else {
            String::new()
        };
        engines.push(ActiveEngine {
            name: "LM Studio".to_string(),
            detail,
            active_workload: active,
        });
    } else if lm_studio_proc {
        engines.push(ActiveEngine {
            name: "LM Studio".to_string(),
            detail: String::new(),
            active_workload: false,
        });
    }

    if llama_cpp_mem > 0 {
        engines.push(ActiveEngine {
            name: "llama.cpp".to_string(),
            detail: format_bytes_short(llama_cpp_mem),
            active_workload: true,
        });
    }

    if mlx_mem > 0 {
        engines.push(ActiveEngine {
            name: "Apple MLX".to_string(),
            detail: format_bytes_short(mlx_mem),
            active_workload: true,
        });
    }

    if jan_mem > 0 {
        engines.push(ActiveEngine {
            name: "Jan".to_string(),
            detail: format_bytes_short(jan_mem),
            active_workload: jan_mem > 512 * 1024 * 1024,
        });
    }

    if comfy_mem > 0 || check_comfyui_port() {
        let detail = if comfy_mem > 0 {
            format_bytes_short(comfy_mem)
        } else {
            "port 8188".to_string()
        };
        engines.push(ActiveEngine {
            name: "ComfyUI".to_string(),
            detail,
            active_workload: true,
        });
    }

    let mut top_procs: Vec<(String, u64)> = proc_totals.into_iter().collect();
    top_procs.sort_by(|a, b| b.1.cmp(&a.1));
    top_procs.truncate(5);

    let mut quittable_apps: Vec<(String, u64)> = quittable_totals
        .into_iter()
        .filter(|(_, m)| *m >= 80 * 1024 * 1024)
        .collect();
    quittable_apps.sort_by(|a, b| b.1.cmp(&a.1));
    quittable_apps.truncate(5);

    let swap_crit = if cfg.swap_alert_gb > 0.0 {
        swap_gb >= cfg.swap_alert_gb
    } else {
        swap_gb >= 2.5
    };

    let health = if matches!(mem_pressure, MemoryPressure::Critical) || swap_crit || ram_pct >= 90.0 {
        HealthLevel::Critical
    } else if matches!(mem_pressure, MemoryPressure::Warning) || swap_gb >= 0.5 || ram_pct >= 75.0 {
        HealthLevel::Caution
    } else {
        HealthLevel::Safe
    };

    SystemSnapshot {
        chip_name,
        total_mem,
        used_mem,
        avail_mem,
        used_swap,
        total_swap,
        ram_pct,
        cpu_pct,
        ssd_avail,
        ssd_total,
        mem_pressure,
        gpu_wired_limit_mb,
        thermal,
        engines,
        ollama_loaded,
        installed_models: fetch_installed_models(),
        top_procs,
        quittable_apps,
        health,
    }
}

fn print_cli(snap: &SystemSnapshot, lang: Lang) {
    let header = format!("=== LOCALAI GUARD v0.5 · {} ===", snap.chip_name);
    println!("\n{}", header.cyan().bold());

    let bar = progress_bar_cli(snap.ram_pct, 12);
    println!(
        "\n{}",
        match lang {
            Lang::Tr => "[Sistem Kaynakları]",
            Lang::En => "[System Resources]",
        }
        .bold()
    );
    println!(
        "  RAM  : {} {:.1}% ({} / {} | {}: {} | Pressure: {:?})",
        bar.cyan(),
        snap.ram_pct,
        format_bytes_short(snap.used_mem).bold(),
        format_bytes_short(snap.total_mem),
        match lang {
            Lang::Tr => "Boş",
            Lang::En => "Free",
        },
        format_bytes_short(snap.avail_mem).green(),
        snap.mem_pressure
    );
    let vram_str = if snap.gpu_wired_limit_mb > 0 {
        format!("{:.0} GB", snap.gpu_wired_limit_mb as f64 / 1024.0)
    } else {
        format!(
            "~{:.0} GB (75%)",
            (snap.total_mem as f64 / (1024.0 * 1024.0 * 1024.0)) * 0.75
        )
    };
    println!(
        "  Swap : {} / {} | CPU: {:.0}% | SSD: {} | GPU Max: {} | Thermal: {:?}",
        format_bytes_short(snap.used_swap).bold(),
        format_bytes_short(snap.total_swap),
        snap.cpu_pct,
        format_bytes_short(snap.ssd_avail).green(),
        vram_str,
        snap.thermal
    );

    println!(
        "\n{}",
        match lang {
            Lang::Tr => "[Aktif Yerel AI Motorları]",
            Lang::En => "[Active Local AI Engines]",
        }
        .bold()
    );
    if snap.engines.is_empty() {
        println!(
            "  {} {}",
            "●".yellow(),
            match lang {
                Lang::Tr => "Aktif motor bulunamadı.",
                Lang::En => "No active local AI engine detected.",
            }
        );
    } else {
        for eng in &snap.engines {
            let dot = if eng.active_workload { "●".green() } else { "●".cyan() };
            if eng.detail.is_empty() {
                println!("  {} {}", dot, eng.name.bold());
            } else {
                println!("  {} {} -> {}", dot, eng.name.bold(), eng.detail.cyan());
            }
        }
    }

    println!(
        "\n{}",
        match lang {
            Lang::Tr => "[En Çok RAM Kullanan 5 Uygulama]",
            Lang::En => "[Top 5 RAM Consumers]",
        }
        .bold()
    );
    for (idx, (name, mem)) in snap.top_procs.iter().enumerate() {
        println!(
            "  {}. {:<24} {}",
            idx + 1,
            truncate_name(name, 22),
            format_bytes_short(*mem).yellow()
        );
    }
    println!();
}

fn run_menubar(initial_config: Config) {
    let mut event_loop = EventLoopBuilder::<UiEvent>::with_user_event().build();
    #[cfg(target_os = "macos")]
    event_loop.set_activation_policy(ActivationPolicy::Accessory);

    let proxy = event_loop.create_proxy();
    let menu_proxy = proxy.clone();
    MenuEvent::set_event_handler(Some(move |event| {
        let _ = menu_proxy.send_event(UiEvent::Menu(event));
    }));

    let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCmd>();
    let mut ui: Option<TrayUi> = None;

    let worker_proxy = proxy.clone();
    let mut worker_cfg = initial_config.clone();
    thread::spawn(move || {
        let mut sys = System::new_all();
        let mut disks = Disks::new_with_refreshed_list();
        let mut last_alert: Option<Instant> = None;

        loop {
            let snap = collect_snapshot(&mut sys, &mut disks, &worker_cfg);

            if worker_cfg.swap_alert_gb > 0.0 && matches!(snap.health, HealthLevel::Critical) {
                let should_alert = last_alert
                    .map(|t| t.elapsed() >= Duration::from_secs(300))
                    .unwrap_or(true);
                if should_alert {
                    let (title, msg) = match worker_cfg.lang() {
                        Lang::Tr => (
                            "LocalAI Guard: Yüksek Bellek/Swap!",
                            format!(
                                "RAM %{:.0} | Swap {}. Hızlı Kontrol menüsünden AI Hazırlık Modunu kullan.",
                                snap.ram_pct,
                                format_bytes_short(snap.used_swap)
                            ),
                        ),
                        Lang::En => (
                            "LocalAI Guard: High Memory/Swap!",
                            format!(
                                "RAM {:.0}% | Swap {}. Use AI Prep Mode in Quick Actions to free RAM.",
                                snap.ram_pct,
                                format_bytes_short(snap.used_swap)
                            ),
                        ),
                    };
                    send_macos_notification(title, &msg);
                    last_alert = Some(Instant::now());
                }
            }

            if worker_proxy.send_event(UiEvent::Snapshot(snap)).is_err() {
                break;
            }

            match cmd_rx.recv_timeout(Duration::from_secs(worker_cfg.refresh_secs.max(1))) {
                Ok(WorkerCmd::UnloadModels) => {
                    let unloaded = unload_all_ollama_models();
                    if unloaded > 0 {
                        let (title, msg) = match worker_cfg.lang() {
                            Lang::Tr => (
                                "LocalAI Guard",
                                format!("{} Ollama modeli RAM'den boşaltıldı.", unloaded),
                            ),
                            Lang::En => (
                                "LocalAI Guard",
                                format!("Unloaded {} Ollama model(s) from RAM.", unloaded),
                            ),
                        };
                        send_macos_notification(title, &msg);
                    }
                    thread::sleep(Duration::from_millis(400));
                }
                Ok(WorkerCmd::UpdateConfig(new_cfg)) => {
                    worker_cfg = new_cfg;
                }
                Ok(WorkerCmd::QuitApp(app)) => {
                    quit_app_gracefully(&app);
                    thread::sleep(Duration::from_millis(600));
                }
                Ok(WorkerCmd::AiPrepMode(apps)) => {
                    let count = apps.len();
                    for app in apps {
                        quit_app_gracefully(&app);
                    }
                    if count > 0 {
                        let (title, msg) = match worker_cfg.lang() {
                            Lang::Tr => (
                                "LocalAI Guard · AI Hazırlık Modu",
                                format!("{} ağır uygulama güvenle kapatılıyor.", count),
                            ),
                            Lang::En => (
                                "LocalAI Guard · AI Prep Mode",
                                format!("Gracefully closing {} heavy app(s) to free RAM.", count),
                            ),
                        };
                        send_macos_notification(title, &msg);
                    }
                    thread::sleep(Duration::from_millis(900));
                }
                Ok(WorkerCmd::OllamaControl(action)) => {
                    match action {
                        "start" => {
                            let _ = Command::new("open").args(["-a", "Ollama"]).spawn();
                        }
                        "stop" => {
                            quit_app_gracefully("Ollama");
                            let _ = Command::new("pkill").args(["-x", "ollama"]).spawn();
                        }
                        "restart" => {
                            quit_app_gracefully("Ollama");
                            let _ = Command::new("pkill").args(["-x", "ollama"]).spawn();
                            thread::sleep(Duration::from_millis(1200));
                            let _ = Command::new("open").args(["-a", "Ollama"]).spawn();
                        }
                        _ => {}
                    }
                    thread::sleep(Duration::from_millis(800));
                }
                Ok(WorkerCmd::Refresh) => {}
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::NewEvents(StartCause::Init) => {
                let menu = Menu::new();

                let header_item = MenuItem::new("⚡ LocalAI Guard v0.5", true, None);
                let ram_item = MenuItem::new("RAM: ...", true, None);
                let stats_item = MenuItem::new("...", true, None);
                let hardware_item = MenuItem::new("...", true, None);

                let engines_item = MenuItem::new("AI: ...", true, None);
                let loaded_item = MenuItem::new("...", true, None);
                let unload_item = MenuItem::new("⚡ ...", false, None);
                let unload_id = unload_item.id().clone();

                // Quick Actions Submenu
                let actions_submenu = Submenu::new("🚀 Quick Actions", true);
                let ai_prep_item = MenuItem::new("🧹 ...", false, None);
                let ai_prep_id = ai_prep_item.id().clone();
                let mut quit_app_items = Vec::new();
                let mut quit_app_ids = Vec::new();
                for _ in 0..3 {
                    let it = MenuItem::new("...", false, None);
                    quit_app_ids.push(it.id().clone());
                    quit_app_items.push(it);
                }
                let ollama_start_item = MenuItem::new("▶️ ...", true, None);
                let ollama_start_id = ollama_start_item.id().clone();
                let ollama_restart_item = MenuItem::new("🔁 ...", true, None);
                let ollama_restart_id = ollama_restart_item.id().clone();
                let ollama_stop_item = MenuItem::new("⏹️ ...", true, None);
                let ollama_stop_id = ollama_stop_item.id().clone();
                let copy_report_item = MenuItem::new("📋 ...", true, None);
                let copy_report_id = copy_report_item.id().clone();

                let _ = actions_submenu.append(&ai_prep_item);
                let _ = actions_submenu.append(&PredefinedMenuItem::separator());
                for it in &quit_app_items {
                    let _ = actions_submenu.append(it);
                }
                let _ = actions_submenu.append(&PredefinedMenuItem::separator());
                let _ = actions_submenu.append(&ollama_start_item);
                let _ = actions_submenu.append(&ollama_restart_item);
                let _ = actions_submenu.append(&ollama_stop_item);
                let _ = actions_submenu.append(&PredefinedMenuItem::separator());
                let _ = actions_submenu.append(&copy_report_item);

                // Model Fit Submenu
                let fit_submenu = Submenu::new("🧠 Model Fit Advisor", true);
                let universal_hdr = MenuItem::new("...", false, None);
                let tier_items: Vec<MenuItem> =
                    (0..4).map(|_| MenuItem::new("...", true, None)).collect();
                let installed_hdr = MenuItem::new("...", false, None);

                let _ = fit_submenu.append(&universal_hdr);
                for it in &tier_items {
                    let _ = fit_submenu.append(it);
                }
                let _ = fit_submenu.append(&PredefinedMenuItem::separator());
                let _ = fit_submenu.append(&installed_hdr);

                // Top Apps
                let top_header = MenuItem::new("...", false, None);
                let top_items: Vec<MenuItem> =
                    (0..5).map(|_| MenuItem::new(" ", true, None)).collect();
                let status_item = MenuItem::new("...", true, None);

                // Settings Submenu
                let settings_submenu = Submenu::new("⚙️ Settings", true);
                let refresh_2_item = MenuItem::new("...", true, None);
                let refresh_2_id = refresh_2_item.id().clone();
                let refresh_5_item = MenuItem::new("...", true, None);
                let refresh_5_id = refresh_5_item.id().clone();
                let refresh_10_item = MenuItem::new("...", true, None);
                let refresh_10_id = refresh_10_item.id().clone();

                let swap_1_item = MenuItem::new("...", true, None);
                let swap_1_id = swap_1_item.id().clone();
                let swap_15_item = MenuItem::new("...", true, None);
                let swap_15_id = swap_15_item.id().clone();
                let swap_3_item = MenuItem::new("...", true, None);
                let swap_3_id = swap_3_item.id().clone();
                let swap_off_item = MenuItem::new("...", true, None);
                let swap_off_id = swap_off_item.id().clone();

                let hide_sys_item = MenuItem::new("...", true, None);
                let hide_sys_id = hide_sys_item.id().clone();
                let lang_toggle_item = MenuItem::new("...", true, None);
                let lang_toggle_id = lang_toggle_item.id().clone();
                let autostart_item = MenuItem::new("...", true, None);
                let autostart_id = autostart_item.id().clone();

                let _ = settings_submenu.append(&refresh_2_item);
                let _ = settings_submenu.append(&refresh_5_item);
                let _ = settings_submenu.append(&refresh_10_item);
                let _ = settings_submenu.append(&PredefinedMenuItem::separator());
                let _ = settings_submenu.append(&swap_1_item);
                let _ = settings_submenu.append(&swap_15_item);
                let _ = settings_submenu.append(&swap_3_item);
                let _ = settings_submenu.append(&swap_off_item);
                let _ = settings_submenu.append(&PredefinedMenuItem::separator());
                let _ = settings_submenu.append(&hide_sys_item);
                let _ = settings_submenu.append(&lang_toggle_item);
                let _ = settings_submenu.append(&autostart_item);

                let refresh_item = MenuItem::new("🔄 Refresh", true, None);
                let refresh_id = refresh_item.id().clone();
                let activity_item = MenuItem::new("📊 Activity Monitor", true, None);
                let activity_id = activity_item.id().clone();
                let quit_item = MenuItem::new("Quit", true, None);
                let quit_id = quit_item.id().clone();

                let _ = menu.append(&header_item);
                let _ = menu.append(&PredefinedMenuItem::separator());
                let _ = menu.append(&ram_item);
                let _ = menu.append(&stats_item);
                let _ = menu.append(&hardware_item);
                let _ = menu.append(&PredefinedMenuItem::separator());
                let _ = menu.append(&engines_item);
                let _ = menu.append(&loaded_item);
                let _ = menu.append(&unload_item);
                let _ = menu.append(&actions_submenu);
                let _ = menu.append(&fit_submenu);
                let _ = menu.append(&PredefinedMenuItem::separator());
                let _ = menu.append(&top_header);
                for it in &top_items {
                    let _ = menu.append(it);
                }
                let _ = menu.append(&PredefinedMenuItem::separator());
                let _ = menu.append(&status_item);
                let _ = menu.append(&PredefinedMenuItem::separator());
                let _ = menu.append(&settings_submenu);
                let _ = menu.append(&refresh_item);
                let _ = menu.append(&activity_item);
                let _ = menu.append(&quit_item);

                let tray_icon = TrayIconBuilder::new()
                    .with_menu(Box::new(menu))
                    .with_title("⚡ ...")
                    .build()
                    .expect("Failed to create tray icon");

                let tray_ui = TrayUi {
                    config: initial_config.clone(),
                    tray_icon,
                    header_item,
                    ram_item,
                    stats_item,
                    hardware_item,
                    engines_item,
                    loaded_item,
                    unload_item,
                    unload_id,
                    actions_submenu,
                    ai_prep_item,
                    ai_prep_id,
                    quit_app_items,
                    quit_app_ids,
                    quit_app_names: Vec::new(),
                    ollama_start_item,
                    ollama_start_id,
                    ollama_restart_item,
                    ollama_restart_id,
                    ollama_stop_item,
                    ollama_stop_id,
                    copy_report_item,
                    copy_report_id,
                    fit_submenu,
                    universal_hdr,
                    tier_items,
                    installed_hdr,
                    installed_items: Vec::new(),
                    installed_sig: Vec::new(),
                    top_header,
                    top_items,
                    status_item,
                    settings_submenu,
                    refresh_2_item,
                    refresh_2_id,
                    refresh_5_item,
                    refresh_5_id,
                    refresh_10_item,
                    refresh_10_id,
                    swap_1_item,
                    swap_1_id,
                    swap_15_item,
                    swap_15_id,
                    swap_3_item,
                    swap_3_id,
                    swap_off_item,
                    swap_off_id,
                    hide_sys_item,
                    hide_sys_id,
                    lang_toggle_item,
                    lang_toggle_id,
                    autostart_item,
                    autostart_id,
                    refresh_item,
                    refresh_id,
                    activity_item,
                    activity_id,
                    quit_item,
                    quit_id,
                    last_snap: None,
                };
                tray_ui.sync_labels();
                ui = Some(tray_ui);
            }
            Event::UserEvent(UiEvent::Snapshot(snap)) => {
                if let Some(ref mut tray_ui) = ui {
                    tray_ui.update(snap);
                }
            }
            Event::UserEvent(UiEvent::Menu(event)) => {
                if let Some(ref mut tray_ui) = ui {
                    let mut config_changed = false;

                    if event.id == tray_ui.quit_id {
                        *control_flow = ControlFlow::Exit;
                    } else if event.id == tray_ui.unload_id {
                        let _ = cmd_tx.send(WorkerCmd::UnloadModels);
                    } else if event.id == tray_ui.refresh_id {
                        let _ = cmd_tx.send(WorkerCmd::Refresh);
                    } else if event.id == tray_ui.activity_id {
                        let _ = Command::new("open").args(["-a", "Activity Monitor"]).spawn();
                    } else if event.id == tray_ui.ollama_start_id {
                        let _ = cmd_tx.send(WorkerCmd::OllamaControl("start"));
                    } else if event.id == tray_ui.ollama_restart_id {
                        let _ = cmd_tx.send(WorkerCmd::OllamaControl("restart"));
                    } else if event.id == tray_ui.ollama_stop_id {
                        let _ = cmd_tx.send(WorkerCmd::OllamaControl("stop"));
                    } else if event.id == tray_ui.copy_report_id {
                        if let Some(ref snap) = tray_ui.last_snap {
                            copy_to_clipboard(&format_diagnostic_report(snap));
                            let msg = match tray_ui.config.lang() {
                                Lang::Tr => "Sistem & AI raporu panoya kopyalandı.",
                                Lang::En => "System & AI report copied to clipboard.",
                            };
                            send_macos_notification("LocalAI Guard", msg);
                        }
                    } else if event.id == tray_ui.ai_prep_id {
                        let apps: Vec<String> = tray_ui
                            .quit_app_names
                            .iter()
                            .filter(|s| !s.is_empty())
                            .cloned()
                            .collect();
                        let _ = cmd_tx.send(WorkerCmd::AiPrepMode(apps));
                    } else if event.id == tray_ui.refresh_2_id {
                        tray_ui.config.refresh_secs = 2;
                        config_changed = true;
                    } else if event.id == tray_ui.refresh_5_id {
                        tray_ui.config.refresh_secs = 5;
                        config_changed = true;
                    } else if event.id == tray_ui.refresh_10_id {
                        tray_ui.config.refresh_secs = 10;
                        config_changed = true;
                    } else if event.id == tray_ui.swap_1_id {
                        tray_ui.config.swap_alert_gb = 1.0;
                        config_changed = true;
                    } else if event.id == tray_ui.swap_15_id {
                        tray_ui.config.swap_alert_gb = 1.5;
                        config_changed = true;
                    } else if event.id == tray_ui.swap_3_id {
                        tray_ui.config.swap_alert_gb = 3.0;
                        config_changed = true;
                    } else if event.id == tray_ui.swap_off_id {
                        tray_ui.config.swap_alert_gb = 0.0;
                        config_changed = true;
                    } else if event.id == tray_ui.hide_sys_id {
                        tray_ui.config.hide_system_procs = !tray_ui.config.hide_system_procs;
                        config_changed = true;
                    } else if event.id == tray_ui.lang_toggle_id {
                        tray_ui.config.lang = match tray_ui.config.lang() {
                            Lang::Tr => Lang::En.as_code().to_string(),
                            Lang::En => Lang::Tr.as_code().to_string(),
                        };
                        config_changed = true;
                    } else if event.id == tray_ui.autostart_id {
                        let next = !is_launch_agent_enabled();
                        toggle_launch_agent(next);
                        tray_ui.sync_labels();
                    } else {
                        for (idx, qid) in tray_ui.quit_app_ids.iter().enumerate() {
                            if &event.id == qid {
                                if let Some(name) = tray_ui.quit_app_names.get(idx) {
                                    if !name.is_empty() {
                                        let _ = cmd_tx.send(WorkerCmd::QuitApp(name.clone()));
                                    }
                                }
                            }
                        }
                    }

                    if config_changed {
                        tray_ui.config.save();
                        tray_ui.sync_labels();
                        let _ = cmd_tx.send(WorkerCmd::UpdateConfig(tray_ui.config.clone()));
                        if let Some(snap) = tray_ui.last_snap.clone() {
                            tray_ui.update(snap);
                        }
                    }
                }
            }
            _ => {}
        }
    });
}

fn launched_as_app_bundle() -> bool {
    std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().contains(".app/Contents/MacOS"))
        .unwrap_or(false)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cfg = Config::load(&args);
    let lang = cfg.lang();

    if args.iter().any(|a| a == "--unload") {
        let count = unload_all_ollama_models();
        match lang {
            Lang::Tr => println!("{} Ollama modeli RAM'den boşaltıldı.", count),
            Lang::En => println!("Unloaded {} Ollama model(s) from RAM.", count),
        }
        return;
    }

    let force_cli = args.iter().any(|a| a == "--cli" || a == "--watch" || a == "-w");
    if args.iter().any(|a| a == "--bar" || a == "--menubar") || (launched_as_app_bundle() && !force_cli) {
        run_menubar(cfg);
        return;
    }

    let mut sys = System::new_all();
    let mut disks = Disks::new_with_refreshed_list();
    thread::sleep(Duration::from_millis(200));

    if args.iter().any(|a| a == "--watch" || a == "-w") {
        loop {
            print!("\x1B[2J\x1B[1;1H");
            let snap = collect_snapshot(&mut sys, &mut disks, &cfg);
            print_cli(&snap, lang);
            println!(
                "{}",
                match lang {
                    Lang::Tr => "Canlı takip (her 2 sn yenilenir) — çıkmak için Ctrl+C",
                    Lang::En => "Live watch (refreshes every 2s) — press Ctrl+C to exit",
                }
                .dimmed()
            );
            thread::sleep(Duration::from_secs(2));
        }
    } else {
        let snap = collect_snapshot(&mut sys, &mut disks, &cfg);
        print_cli(&snap, lang);
    }
}
