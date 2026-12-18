use colored::Colorize;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;
use std::process::Command;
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
    fn detect(args: &[String]) -> Self {
        if args.iter().any(|a| a == "--tr") {
            return Lang::Tr;
        }
        if args.iter().any(|a| a == "--en") {
            return Lang::En;
        }
        if let Ok(lang) = std::env::var("LANG") {
            if lang.to_lowercase().starts_with("tr") {
                return Lang::Tr;
            }
        }
        Lang::En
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

#[derive(Debug, Clone, Copy)]
enum HealthLevel {
    Safe,
    Caution,
    Critical,
}

#[derive(Debug)]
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
    engines: Vec<ActiveEngine>,
    ollama_loaded: Vec<OllamaModel>,
    installed_models: Vec<InstalledModel>,
    top_procs: Vec<(String, u64)>,
    health: HealthLevel,
}

#[derive(Debug)]
enum WorkerCmd {
    Refresh,
    UnloadModels,
}

#[derive(Debug)]
enum UiEvent {
    Snapshot(SystemSnapshot),
    Menu(MenuEvent),
}

struct TrayUi {
    lang: Lang,
    tray_icon: TrayIcon,
    header_item: MenuItem,
    ram_item: MenuItem,
    stats_item: MenuItem,
    ssd_item: MenuItem,
    engines_item: MenuItem,
    loaded_item: MenuItem,
    unload_item: MenuItem,
    unload_id: MenuId,
    tier_items: Vec<MenuItem>,
    installed_items: Vec<MenuItem>,
    top_items: Vec<MenuItem>,
    status_item: MenuItem,
    refresh_id: MenuId,
    activity_id: MenuId,
    quit_id: MenuId,
}

impl TrayUi {
    fn update(&self, snap: &SystemSnapshot) {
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
            "⚡ LocalAI Guard · {}",
            truncate_name(&snap.chip_name, 18)
        ));

        let bar = progress_bar_compact(snap.ram_pct, 8);
        self.ram_item.set_text(format!(
            "RAM {} {:.0}% ({}/{})",
            bar,
            snap.ram_pct,
            format_bytes_short(snap.used_mem),
            format_bytes_short(snap.total_mem)
        ));

        let free_label = match self.lang {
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

        let ssd_label = match self.lang {
            Lang::Tr => "SSD Boş",
            Lang::En => "SSD Free",
        };
        self.ssd_item.set_text(format!(
            "{}: {} / {}",
            ssd_label,
            format_bytes_short(snap.ssd_avail),
            format_bytes_short(snap.ssd_total)
        ));

        if snap.engines.is_empty() {
            self.engines_item.set_text(match self.lang {
                Lang::Tr => "AI Motorları: Aktif yok",
                Lang::En => "AI Engines: None active",
            });
            self.loaded_item.set_text(match self.lang {
                Lang::Tr => "Aktif Model: Yok",
                Lang::En => "Loaded Model: None",
            });
        } else {
            let names: Vec<String> = snap.engines.iter().map(|e| e.name.clone()).collect();
            self.engines_item.set_text(format!(
                "AI: {}",
                truncate_name(&names.join(" · "), 30)
            ));

            let details: Vec<String> = snap
                .engines
                .iter()
                .filter(|e| !e.detail.is_empty())
                .map(|e| format!("{}: {}", e.name, e.detail))
                .collect();

            if details.is_empty() {
                self.loaded_item.set_text(match self.lang {
                    Lang::Tr => "Aktif Model: Beklemede",
                    Lang::En => "Loaded Model: Idle",
                });
            } else {
                self.loaded_item.set_text(truncate_name(&details.join(" | "), 36));
            }
        }

        if snap.ollama_loaded.is_empty() {
            self.unload_item.set_text(match self.lang {
                Lang::Tr => "⚡ RAM'den Boşalt (yüklü yok)",
                Lang::En => "⚡ Unload Ollama RAM (none)",
            });
            self.unload_item.set_enabled(false);
        } else {
            let total_loaded: u64 = snap.ollama_loaded.iter().map(|m| m.size).sum();
            self.unload_item.set_text(match self.lang {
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

        // Universal RAM Fit Guide (works for Ollama, LM Studio, MLX, llama.cpp)
        let loaded_mem: u64 = snap.ollama_loaded.iter().map(|x| x.size).sum();
        let effective_free_gb =
            snap.avail_mem.saturating_add(loaded_mem) as f64 / (1024.0 * 1024.0 * 1024.0);

        let tiers: [(&str, f64); 4] = [
            ("3B–4B (Q4 ~2.8 GB)", 2.8),
            ("7B–8B (Q4 ~5.5 GB)", 5.5),
            ("12B–14B (Q4 ~9.5 GB)", 9.5),
            ("24B–32B (Q4 ~19 GB)", 19.0),
        ];

        for (i, item) in self.tier_items.iter().enumerate() {
            if let Some((label, req_gb)) = tiers.get(i) {
                let (icon, verdict) = fit_verdict(effective_free_gb, *req_gb, self.lang);
                item.set_text(format!("{} {} — {}", icon, label, verdict));
            }
        }

        if snap.installed_models.is_empty() {
            for (i, item) in self.installed_items.iter().enumerate() {
                if i == 0 {
                    item.set_text(match self.lang {
                        Lang::Tr => "Kurulu Ollama modeli yok",
                        Lang::En => "No Ollama models installed",
                    });
                } else {
                    item.set_text("—");
                }
            }
        } else {
            for (i, item) in self.installed_items.iter().enumerate() {
                if let Some(m) = snap.installed_models.get(i) {
                    let req_gb = (m.size as f64 / (1024.0 * 1024.0 * 1024.0)) * 1.15;
                    let (icon, verdict) = fit_verdict(effective_free_gb, req_gb, self.lang);
                    item.set_text(format!(
                        "{} {} ({}) — {}",
                        icon,
                        truncate_name(&m.name, 18),
                        format_bytes_short(m.size),
                        verdict
                    ));
                } else {
                    item.set_text("—");
                }
            }
        }

        for (i, item) in self.top_items.iter().enumerate() {
            if let Some((name, mem)) = snap.top_procs.get(i) {
                item.set_text(format!(
                    "{}. {} — {}",
                    i + 1,
                    truncate_name(name, 20),
                    format_bytes_short(*mem)
                ));
            } else {
                item.set_text("—");
            }
        }

        let status_text = match (snap.health, self.lang) {
            (HealthLevel::Safe, Lang::Tr) => "🟢 RAHAT · Yerel AI için uygun",
            (HealthLevel::Caution, Lang::Tr) => "🟡 DİKKAT · Bellek yoğunlaşıyor",
            (HealthLevel::Critical, Lang::Tr) => "🔴 KRİTİK · Yüksek RAM/Swap!",
            (HealthLevel::Safe, Lang::En) => "🟢 SAFE · Ready for Local AI",
            (HealthLevel::Caution, Lang::En) => "🟡 CAUTION · Memory rising",
            (HealthLevel::Critical, Lang::En) => "🔴 CRITICAL · High RAM/Swap!",
        };
        self.status_item.set_text(status_text);
    }
}

fn fit_verdict(free_gb: f64, need_gb: f64, lang: Lang) -> (&'static str, &'static str) {
    if free_gb >= need_gb + 1.0 {
        (
            "✅",
            match lang {
                Lang::Tr => "Rahat",
                Lang::En => "Fits",
            },
        )
    } else if free_gb + 1.0 >= need_gb {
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

fn group_process_name(raw: &str) -> String {
    if raw.starts_with("Google Chrome") {
        return "Google Chrome".to_string();
    }
    if raw.starts_with("Code Helper") || raw.starts_with("Visual Studio Code") {
        return "VS Code".to_string();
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
    parsed.models.truncate(4);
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

fn send_macos_notification(title: &str, message: &str) {
    let safe_title = title.replace('"', "'");
    let safe_msg = message.replace('"', "'");
    let script = format!(
        "display notification \"{}\" with title \"{}\"",
        safe_msg, safe_title
    );
    let _ = Command::new("osascript").args(["-e", &script]).spawn();
}

fn collect_snapshot(sys: &mut System, disks: &mut Disks) -> SystemSnapshot {
    sys.refresh_all();
    disks.refresh(true);

    let total_mem = sys.total_memory();
    let used_mem = sys.used_memory();
    let avail_mem = sys.available_memory();
    let used_swap = sys.used_swap();
    let total_swap = sys.total_swap();
    let cpu_pct = sys.global_cpu_usage();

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

        if lower_name.contains("gemini") {
            continue;
        }
        let grouped = group_process_name(&raw_name);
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
            lm_models
                .iter()
                .take(2)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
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

    let health = if swap_gb >= 1.5 || ram_pct >= 88.0 {
        HealthLevel::Critical
    } else if swap_gb >= 0.5 || ram_pct >= 72.0 {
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
        engines,
        ollama_loaded,
        installed_models: fetch_installed_models(),
        top_procs,
        health,
    }
}

fn print_cli(snap: &SystemSnapshot, lang: Lang) {
    let header = match lang {
        Lang::Tr => format!("=== LOCALAI GUARD v0.4 · {} ===", snap.chip_name),
        Lang::En => format!("=== LOCALAI GUARD v0.4 · {} ===", snap.chip_name),
    };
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
        "  RAM  : {} {:.1}% ({} / {} | {}: {})",
        bar.cyan(),
        snap.ram_pct,
        format_bytes_short(snap.used_mem).bold(),
        format_bytes_short(snap.total_mem),
        match lang {
            Lang::Tr => "Boş",
            Lang::En => "Free",
        },
        format_bytes_short(snap.avail_mem).green()
    );
    println!(
        "  Swap : {} / {}  |  CPU: {:.0}%  |  SSD {}: {} / {}",
        format_bytes_short(snap.used_swap).bold(),
        format_bytes_short(snap.total_swap),
        snap.cpu_pct,
        match lang {
            Lang::Tr => "Boş",
            Lang::En => "Free",
        },
        format_bytes_short(snap.ssd_avail).green(),
        format_bytes_short(snap.ssd_total)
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
                Lang::Tr => "Aktif motor bulunamadı (Ollama, LM Studio, MLX, llama.cpp, ComfyUI).",
                Lang::En => "No active local AI engine detected (Ollama, LM Studio, MLX, llama.cpp, ComfyUI).",
            }
        );
    } else {
        for eng in &snap.engines {
            let dot = if eng.active_workload { "●".green() } else { "●".cyan() };
            if eng.detail.is_empty() {
                println!(
                    "  {} {} ({})",
                    dot,
                    eng.name.bold(),
                    match lang {
                        Lang::Tr => "aktif, yüklü model yok",
                        Lang::En => "running, idle",
                    }
                );
            } else {
                println!("  {} {} -> {}", dot, eng.name.bold(), eng.detail.cyan());
            }
        }
    }

    if !snap.ollama_loaded.is_empty() {
        for m in &snap.ollama_loaded {
            println!(
                "     ↳ {} (RAM: {} | GPU/VRAM: {})",
                m.name.cyan(),
                format_bytes_short(m.size),
                format_bytes_short(m.size_vram)
            );
        }
    }

    println!(
        "\n{}",
        match lang {
            Lang::Tr => "[Anlık Model Sığma Rehberi (Q4 Tahmini)]",
            Lang::En => "[Live Model Fit Guide (Q4 Estimate)]",
        }
        .bold()
    );
    let loaded_mem: u64 = snap.ollama_loaded.iter().map(|x| x.size).sum();
    let free_gb = snap.avail_mem.saturating_add(loaded_mem) as f64 / (1024.0 * 1024.0 * 1024.0);
    for (label, req_gb) in [
        ("3B–4B  (~2.8 GB)", 2.8),
        ("7B–8B  (~5.5 GB)", 5.5),
        ("12B–14B (~9.5 GB)", 9.5),
        ("24B–32B (~19 GB)", 19.0),
    ] {
        let (icon, verdict) = fit_verdict(free_gb, req_gb, lang);
        println!("  {} {:<20} {}", icon, label, verdict);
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

    println!(
        "\n{}",
        match lang {
            Lang::Tr => "[Durum]",
            Lang::En => "[Health]",
        }
        .bold()
    );
    match (snap.health, lang) {
        (HealthLevel::Critical, Lang::Tr) => {
            println!("  {} Yüksek RAM veya SSD swap baskısı!", "KRİTİK:".red().bold())
        }
        (HealthLevel::Caution, Lang::Tr) => {
            println!("  {} Bellek yoğunlaşıyor.", "DİKKAT:".yellow().bold())
        }
        (HealthLevel::Safe, Lang::Tr) => {
            println!("  {} Sistem ferah, yerel AI için uygun.", "RAHAT:".green().bold())
        }
        (HealthLevel::Critical, Lang::En) => {
            println!("  {} High RAM/SSD swap pressure!", "CRITICAL:".red().bold())
        }
        (HealthLevel::Caution, Lang::En) => {
            println!("  {} Memory pressure rising.", "CAUTION:".yellow().bold())
        }
        (HealthLevel::Safe, Lang::En) => {
            println!("  {} System healthy and ready for local AI.", "SAFE:".green().bold())
        }
    }
    println!();
}

fn run_menubar(lang: Lang) {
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
    thread::spawn(move || {
        let mut sys = System::new_all();
        let mut disks = Disks::new_with_refreshed_list();
        let mut last_alert: Option<Instant> = None;

        loop {
            let snap = collect_snapshot(&mut sys, &mut disks);

            if matches!(snap.health, HealthLevel::Critical) {
                let should_alert = last_alert
                    .map(|t| t.elapsed() >= Duration::from_secs(300))
                    .unwrap_or(true);
                if should_alert {
                    let (title, msg) = match lang {
                        Lang::Tr => (
                            "LocalAI Guard: Yüksek Bellek/Swap!",
                            format!(
                                "RAM %{:.0} | Swap {}. SSD sağlığı için ağır uygulamaları veya modeli kapat.",
                                snap.ram_pct,
                                format_bytes_short(snap.used_swap)
                            ),
                        ),
                        Lang::En => (
                            "LocalAI Guard: High Memory/Swap!",
                            format!(
                                "RAM {:.0}% | Swap {}. Close heavy apps or unload AI models to protect your SSD.",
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

            match cmd_rx.recv_timeout(Duration::from_secs(3)) {
                Ok(WorkerCmd::UnloadModels) => {
                    let unloaded = unload_all_ollama_models();
                    if unloaded > 0 {
                        let (title, msg) = match lang {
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

                let header_item = MenuItem::new("⚡ LocalAI Guard", true, None);
                let ram_item = MenuItem::new("RAM: ...", true, None);
                let stats_item = MenuItem::new("...", true, None);
                let ssd_item = MenuItem::new("SSD: ...", true, None);

                let engines_item = MenuItem::new("AI: ...", true, None);
                let loaded_item = MenuItem::new("...", true, None);
                let unload_item = MenuItem::new(
                    match lang {
                        Lang::Tr => "⚡ RAM'den Boşalt",
                        Lang::En => "⚡ Unload Ollama RAM",
                    },
                    false,
                    None,
                );
                let unload_id = unload_item.id().clone();

                let fit_submenu = Submenu::new(
                    match lang {
                        Lang::Tr => "🧠 Ne Sığar? (Model Rehberi)",
                        Lang::En => "🧠 Model Fit Advisor",
                    },
                    true,
                );

                let universal_hdr = MenuItem::new(
                    match lang {
                        Lang::Tr => "Genel Boyut Rehberi (Q4):",
                        Lang::En => "Universal Size Guide (Q4):",
                    },
                    false,
                    None,
                );
                let tier_items: Vec<MenuItem> = (0..4)
                    .map(|_| MenuItem::new("...", true, None))
                    .collect();

                let installed_hdr = MenuItem::new(
                    match lang {
                        Lang::Tr => "Kurulu Ollama Modelleri:",
                        Lang::En => "Installed Ollama Models:",
                    },
                    false,
                    None,
                );
                let installed_items: Vec<MenuItem> = (0..4)
                    .map(|_| MenuItem::new("—", true, None))
                    .collect();

                let _ = fit_submenu.append(&universal_hdr);
                for item in &tier_items {
                    let _ = fit_submenu.append(item);
                }
                let _ = fit_submenu.append(&PredefinedMenuItem::separator());
                let _ = fit_submenu.append(&installed_hdr);
                for item in &installed_items {
                    let _ = fit_submenu.append(item);
                }

                let top_header = MenuItem::new(
                    match lang {
                        Lang::Tr => "En Çok RAM Kullananlar:",
                        Lang::En => "Top RAM Consumers:",
                    },
                    false,
                    None,
                );
                let top_items: Vec<MenuItem> = (0..5)
                    .map(|_| MenuItem::new("—", true, None))
                    .collect();

                let status_item = MenuItem::new("...", true, None);

                let refresh_item = MenuItem::new(
                    match lang {
                        Lang::Tr => "🔄 Şimdi Yenile",
                        Lang::En => "🔄 Refresh Now",
                    },
                    true,
                    None,
                );
                let refresh_id = refresh_item.id().clone();

                let activity_item = MenuItem::new(
                    match lang {
                        Lang::Tr => "📊 Etkinlik Monitörü",
                        Lang::En => "📊 Activity Monitor",
                    },
                    true,
                    None,
                );
                let activity_id = activity_item.id().clone();

                let quit_item = MenuItem::new(
                    match lang {
                        Lang::Tr => "Çıkış",
                        Lang::En => "Quit",
                    },
                    true,
                    None,
                );
                let quit_id = quit_item.id().clone();

                let _ = menu.append(&header_item);
                let _ = menu.append(&PredefinedMenuItem::separator());
                let _ = menu.append(&ram_item);
                let _ = menu.append(&stats_item);
                let _ = menu.append(&ssd_item);
                let _ = menu.append(&PredefinedMenuItem::separator());
                let _ = menu.append(&engines_item);
                let _ = menu.append(&loaded_item);
                let _ = menu.append(&unload_item);
                let _ = menu.append(&fit_submenu);
                let _ = menu.append(&PredefinedMenuItem::separator());
                let _ = menu.append(&top_header);
                for item in &top_items {
                    let _ = menu.append(item);
                }
                let _ = menu.append(&PredefinedMenuItem::separator());
                let _ = menu.append(&status_item);
                let _ = menu.append(&PredefinedMenuItem::separator());
                let _ = menu.append(&refresh_item);
                let _ = menu.append(&activity_item);
                let _ = menu.append(&quit_item);

                let tray_icon = TrayIconBuilder::new()
                    .with_menu(Box::new(menu))
                    .with_title("⚡ ...")
                    .build()
                    .expect("Failed to create tray icon");

                ui = Some(TrayUi {
                    lang,
                    tray_icon,
                    header_item,
                    ram_item,
                    stats_item,
                    ssd_item,
                    engines_item,
                    loaded_item,
                    unload_item,
                    unload_id,
                    tier_items,
                    installed_items,
                    top_items,
                    status_item,
                    refresh_id,
                    activity_id,
                    quit_id,
                });
            }
            Event::UserEvent(UiEvent::Snapshot(snap)) => {
                if let Some(ref tray_ui) = ui {
                    tray_ui.update(&snap);
                }
            }
            Event::UserEvent(UiEvent::Menu(event)) => {
                if let Some(ref tray_ui) = ui {
                    if event.id == tray_ui.quit_id {
                        *control_flow = ControlFlow::Exit;
                    } else if event.id == tray_ui.unload_id {
                        let _ = cmd_tx.send(WorkerCmd::UnloadModels);
                    } else if event.id == tray_ui.refresh_id {
                        let _ = cmd_tx.send(WorkerCmd::Refresh);
                    } else if event.id == tray_ui.activity_id {
                        let _ = Command::new("open").args(["-a", "Activity Monitor"]).spawn();
                    }
                }
            }
            _ => {}
        }
    });
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let lang = Lang::detect(&args);

    if args.iter().any(|a| a == "--unload") {
        let count = unload_all_ollama_models();
        match lang {
            Lang::Tr => println!("{} Ollama modeli RAM'den boşaltıldı.", count),
            Lang::En => println!("Unloaded {} Ollama model(s) from RAM.", count),
        }
        return;
    }

    if args.iter().any(|a| a == "--bar" || a == "--menubar") {
        run_menubar(lang);
        return;
    }

    let mut sys = System::new_all();
    let mut disks = Disks::new_with_refreshed_list();
    thread::sleep(Duration::from_millis(200));

    if args.iter().any(|a| a == "--watch" || a == "-w") {
        loop {
            print!("\x1B[2J\x1B[1;1H");
            let snap = collect_snapshot(&mut sys, &mut disks);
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
        let snap = collect_snapshot(&mut sys, &mut disks);
        print_cli(&snap, lang);
    }
}
