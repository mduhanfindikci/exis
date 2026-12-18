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

#[derive(Debug, Clone, Copy)]
enum HealthLevel {
    Safe,
    Caution,
    Critical,
}

#[derive(Debug)]
struct SystemSnapshot {
    total_mem: u64,
    used_mem: u64,
    avail_mem: u64,
    used_swap: u64,
    total_swap: u64,
    chip_name: String,
    ram_pct: f64,
    cpu_pct: f32,
    ssd_avail: u64,
    ssd_total: u64,
    ollama_loaded: Result<Vec<OllamaModel>, String>,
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
    swap_cpu_item: MenuItem,
    ssd_item: MenuItem,
    ollama_item: MenuItem,
    unload_item: MenuItem,
    unload_id: MenuId,
    fit_items: Vec<MenuItem>,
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

        let ai_badge = match &snap.ollama_loaded {
            Ok(models) if !models.is_empty() => format!(" · {} AI", models.len()),
            _ => String::new(),
        };

        let title = format!("{} {:.0}%{}", dot, snap.ram_pct, ai_badge);
        self.tray_icon.set_title(Some(&title));

        self.header_item.set_text(format!(
            "⚡ OLLAMA GUARD v0.3   ·   {}",
            snap.chip_name
        ));

        let bar = progress_bar_dots(snap.ram_pct, 10);
        let free_label = match self.lang {
            Lang::Tr => "Boşta",
            Lang::En => "Free",
        };
        self.ram_item.set_text(format!(
            "RAM   {}   {:.1}%    ({} / {}  ·  {}: {})   ",
            bar,
            snap.ram_pct,
            format_bytes(snap.used_mem),
            format_bytes(snap.total_mem),
            free_label,
            format_bytes(snap.avail_mem)
        ));

        self.swap_cpu_item.set_text(format!(
            "CPU: {:.0}%   |   Swap: {} / {}",
            snap.cpu_pct,
            format_bytes(snap.used_swap),
            format_bytes(snap.total_swap)
        ));

        let ssd_label = match self.lang {
            Lang::Tr => "SSD Boş",
            Lang::En => "SSD Free",
        };
        self.ssd_item.set_text(format!(
            "{}: {} / {}",
            ssd_label,
            format_bytes(snap.ssd_avail),
            format_bytes(snap.ssd_total)
        ));

        match &snap.ollama_loaded {
            Ok(models) if models.is_empty() => {
                self.ollama_item.set_text(match self.lang {
                    Lang::Tr => "Ollama: Aktif (yüklü model yok)",
                    Lang::En => "Ollama: Running (no model loaded)",
                });
                self.unload_item.set_text(match self.lang {
                    Lang::Tr => "⚡ Modeli RAM'den Boşalt (yüklü yok)",
                    Lang::En => "⚡ Unload Models from RAM (none)",
                });
                self.unload_item.set_enabled(false);
            }
            Ok(models) => {
                let list: Vec<String> = models
                    .iter()
                    .map(|m| format!("{} ({})", m.name, format_bytes(m.size)))
                    .collect();
                self.ollama_item
                    .set_text(format!("Ollama: {}", list.join(", ")));
                let total_loaded: u64 = models.iter().map(|m| m.size).sum();
                self.unload_item.set_text(match self.lang {
                    Lang::Tr => format!(
                        "⚡ RAM'den Boşalt ({} model — ~{} açılır)",
                        models.len(),
                        format_bytes(total_loaded)
                    ),
                    Lang::En => format!(
                        "⚡ Unload {} Model(s) (free ~{})",
                        models.len(),
                        format_bytes(total_loaded)
                    ),
                });
                self.unload_item.set_enabled(true);
            }
            Err(_) => {
                self.ollama_item.set_text(match self.lang {
                    Lang::Tr => "Ollama: Kapalı",
                    Lang::En => "Ollama: Stopped",
                });
                self.unload_item.set_text(match self.lang {
                    Lang::Tr => "⚡ Modeli RAM'den Boşalt (servis kapalı)",
                    Lang::En => "⚡ Unload Models (Ollama stopped)",
                });
                self.unload_item.set_enabled(false);
            }
        }

        // Model Fit Advisor
        if snap.installed_models.is_empty() {
            for (i, item) in self.fit_items.iter().enumerate() {
                if i == 0 {
                    item.set_text(match self.lang {
                        Lang::Tr => "Kurulu Ollama modeli bulunamadı",
                        Lang::En => "No installed Ollama models found",
                    });
                } else {
                    item.set_text("-");
                }
            }
        } else {
            let loaded_mem: u64 = match &snap.ollama_loaded {
                Ok(m) => m.iter().map(|x| x.size).sum(),
                Err(_) => 0,
            };
            let effective_free = snap.avail_mem.saturating_add(loaded_mem);

            for (i, item) in self.fit_items.iter().enumerate() {
                if let Some(m) = snap.installed_models.get(i) {
                    let est_need = ((m.size as f64) * 1.15) as u64;
                    let (icon, verdict) = if effective_free >= est_need + (1024 * 1024 * 1024) {
                        (
                            "✅",
                            match self.lang {
                                Lang::Tr => "Rahat sığar",
                                Lang::En => "Fits easily",
                            },
                        )
                    } else if effective_free + (1024 * 1024 * 1024) >= est_need {
                        (
                            "⚠️",
                            match self.lang {
                                Lang::Tr => "Swap riski",
                                Lang::En => "Swap risk",
                            },
                        )
                    } else {
                        (
                            "❌",
                            match self.lang {
                                Lang::Tr => "RAM yetersiz",
                                Lang::En => "Low RAM",
                            },
                        )
                    };
                    item.set_text(format!(
                        "{} {} ({}) — {}",
                        icon,
                        truncate_name(&m.name, 22),
                        format_bytes(m.size),
                        verdict
                    ));
                } else {
                    item.set_text("-");
                }
            }
        }

        for (i, item) in self.top_items.iter().enumerate() {
            if let Some((name, mem)) = snap.top_procs.get(i) {
                item.set_text(format!(
                    "  {}. {} — {}",
                    i + 1,
                    truncate_name(name, 26),
                    format_bytes(*mem)
                ));
            } else {
                item.set_text("  -");
            }
        }

        let status_text = match (snap.health, self.lang) {
            (HealthLevel::Safe, Lang::Tr) => "🟢 RAHAT — Yerel AI için uygun (3 sn canlı)",
            (HealthLevel::Caution, Lang::Tr) => "🟡 DİKKAT — Bellek yoğun",
            (HealthLevel::Critical, Lang::Tr) => "🔴 KRİTİK — Yüksek RAM/Swap baskısı!",
            (HealthLevel::Safe, Lang::En) => "🟢 SAFE — Ready for local AI (3s live)",
            (HealthLevel::Caution, Lang::En) => "🟡 CAUTION — Memory pressure rising",
            (HealthLevel::Critical, Lang::En) => "🔴 CRITICAL — High RAM/Swap pressure!",
        };
        self.status_item.set_text(status_text);
    }
}

fn progress_bar(pct: f64, width: usize) -> String {
    let clamped = pct.clamp(0.0, 100.0);
    let filled = ((clamped / 100.0) * width as f64).round() as usize;
    let empty = width.saturating_sub(filled);
    format!("[{}{}]", "█".repeat(filled), "░".repeat(empty))
}

fn progress_bar_dots(pct: f64, width: usize) -> String {
    let clamped = pct.clamp(0.0, 100.0);
    let filled = ((clamped / 100.0) * width as f64).round() as usize;
    let empty = width.saturating_sub(filled);
    let mut dots = Vec::with_capacity(width);
    for _ in 0..filled { dots.push("●"); }
    for _ in 0..empty { dots.push("○"); }
    dots.join(" ")
}

fn format_bytes(bytes: u64) -> String {
    let gb = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    if gb >= 1.0 {
        format!("{:.2} GB", gb)
    } else {
        let mb = bytes as f64 / (1024.0 * 1024.0);
        format!("{:.0} MB", mb)
    }
}

fn truncate_name(s: &str, max_chars: usize) -> String {
    if s.chars().count() > max_chars {
        let mut t: String = s.chars().take(max_chars - 1).collect();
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
        return "Visual Studio Code".to_string();
    }
    if raw.starts_with("com.apple.WebKit") || raw.starts_with("Safari") {
        return "Safari".to_string();
    }
    if raw.eq_ignore_ascii_case("ollama") || raw.starts_with("Ollama") {
        return "Ollama".to_string();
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
        .timeout(Duration::from_secs(1))
        .call()
        .map_err(|e| e.to_string())?;
    let body = resp.into_string().map_err(|e| e.to_string())?;
    let parsed: OllamaPsResponse = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    Ok(parsed.models)
}

fn fetch_installed_models() -> Vec<InstalledModel> {
    let Ok(resp) = ureq::get("http://127.0.0.1:11434/api/tags")
        .timeout(Duration::from_secs(1))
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

fn unload_all_models() -> usize {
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
    for process in sys.processes().values() {
        let raw_name = process.name().to_string_lossy().into_owned();
        if raw_name.to_lowercase().contains("gemini") {
            continue;
        }
        let grouped = group_process_name(&raw_name);
        *proc_totals.entry(grouped).or_insert(0) += process.memory();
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
        total_mem,
        used_mem,
        avail_mem,
        used_swap,
        total_swap,
        chip_name,
        ram_pct,
        cpu_pct,
        ssd_avail,
        ssd_total,
        ollama_loaded: fetch_ollama_models(),
        installed_models: fetch_installed_models(),
        top_procs,
        health,
    }
}

fn print_cli(snap: &SystemSnapshot, lang: Lang) {
    let header = match lang {
        Lang::Tr => "=== OLLAMA GUARD v0.3 (macOS Bellek & Yerel AI Kokpiti) ===",
        Lang::En => "=== OLLAMA GUARD v0.3 (macOS Memory & Local AI Cockpit) ===",
    };
    println!("\n{}", header.cyan().bold());

    let bar = progress_bar(snap.ram_pct, 14);
    println!(
        "\n{}",
        match lang {
            Lang::Tr => "[Sistem Kaynakları]",
            Lang::En => "[System Resources]",
        }
        .bold()
    );
    println!(
        "  RAM  : {} {:.1}%  ({} / {} | {}: {})",
        bar.cyan(),
        snap.ram_pct,
        format_bytes(snap.used_mem).bold(),
        format_bytes(snap.total_mem),
        match lang {
            Lang::Tr => "Boşta",
            Lang::En => "Free",
        },
        format_bytes(snap.avail_mem).green()
    );
    println!(
        "  Swap : {} / {}   |   CPU: {:.0}%   |   SSD {}: {} / {}",
        format_bytes(snap.used_swap).bold(),
        format_bytes(snap.total_swap),
        snap.cpu_pct,
        match lang {
            Lang::Tr => "Boş",
            Lang::En => "Free",
        },
        format_bytes(snap.ssd_avail).green(),
        format_bytes(snap.ssd_total)
    );

    println!(
        "\n{}",
        match lang {
            Lang::Tr => "[Yerel Ollama Servisi]",
            Lang::En => "[Local Ollama Service]",
        }
        .bold()
    );
    match &snap.ollama_loaded {
        Ok(models) if models.is_empty() => {
            println!(
                "  {} {}",
                "●".green(),
                match lang {
                    Lang::Tr => "Servis aktif, şu an RAM'de yüklü model yok.",
                    Lang::En => "Service running, no model currently loaded in RAM.",
                }
            );
        }
        Ok(models) => {
            for m in models {
                println!(
                    "  {} {} -> {} (GPU/VRAM: {})",
                    "●".green(),
                    m.name.cyan().bold(),
                    format_bytes(m.size),
                    format_bytes(m.size_vram)
                );
            }
        }
        Err(_) => {
            println!(
                "  {} {}",
                "●".yellow(),
                match lang {
                    Lang::Tr => "Ollama servisi kapalı (açmak için: open -a Ollama)",
                    Lang::En => "Ollama service stopped (run: open -a Ollama)",
                }
            );
        }
    }

    if !snap.installed_models.is_empty() {
        println!(
            "\n{}",
            match lang {
                Lang::Tr => "[Kurulu Modeller — RAM Uygunluğu]",
                Lang::En => "[Installed Models — RAM Fit Advisor]",
            }
            .bold()
        );
        let loaded_mem: u64 = match &snap.ollama_loaded {
            Ok(m) => m.iter().map(|x| x.size).sum(),
            Err(_) => 0,
        };
        let effective_free = snap.avail_mem.saturating_add(loaded_mem);

        for m in &snap.installed_models {
            let est_need = ((m.size as f64) * 1.15) as u64;
            let badge = if effective_free >= est_need + (1024 * 1024 * 1024) {
                match lang {
                    Lang::Tr => "✓ Rahat sığar".green(),
                    Lang::En => "✓ Fits easily".green(),
                }
            } else if effective_free + (1024 * 1024 * 1024) >= est_need {
                match lang {
                    Lang::Tr => "! Swap riski".yellow(),
                    Lang::En => "! Swap risk".yellow(),
                }
            } else {
                match lang {
                    Lang::Tr => "✗ RAM yetersiz".red(),
                    Lang::En => "✗ Insufficient RAM".red(),
                }
            };
            println!(
                "  • {:<26} {:<10} {}",
                truncate_name(&m.name, 24),
                format_bytes(m.size),
                badge
            );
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
            "  {}. {:<28} {}",
            idx + 1,
            truncate_name(name, 26),
            format_bytes(*mem).yellow()
        );
    }

    println!(
        "\n{}",
        match lang {
            Lang::Tr => "[Durum Değerlendirmesi]",
            Lang::En => "[Health Verdict]",
        }
        .bold()
    );
    match (snap.health, lang) {
        (HealthLevel::Critical, Lang::Tr) => println!(
            "  {} RAM sınıra dayandı veya SSD swap yüksek. Ağır uygulamaları kapat veya modelleri boşalt.",
            "KRİTİK:".red().bold()
        ),
        (HealthLevel::Caution, Lang::Tr) => println!(
            "  {} Bellek yoğun. Büyük model açarken arka plan sekmelerini azaltman önerilir.",
            "DİKKAT:".yellow().bold()
        ),
        (HealthLevel::Safe, Lang::Tr) => println!(
            "  {} Sistem ferah. Yerel yapay zeka modeli çalıştırmak için uygun.",
            "RAHAT:".green().bold()
        ),
        (HealthLevel::Critical, Lang::En) => println!(
            "  {} High RAM/SSD swap pressure. Close heavy apps or unload active Ollama models.",
            "CRITICAL:".red().bold()
        ),
        (HealthLevel::Caution, Lang::En) => println!(
            "  {} Memory pressure rising. Consider closing browser tabs before loading large models.",
            "CAUTION:".yellow().bold()
        ),
        (HealthLevel::Safe, Lang::En) => println!(
            "  {} System is healthy and ready for local LLM workloads.",
            "SAFE:".green().bold()
        ),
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
                            "ollama-guard: Yüksek Bellek/Swap!",
                            format!(
                                "RAM %{:.0} | Swap {}. SSD sağlığı için gereksiz sekmeleri veya modeli kapat.",
                                snap.ram_pct,
                                format_bytes(snap.used_swap)
                            ),
                        ),
                        Lang::En => (
                            "ollama-guard: High Memory/Swap!",
                            format!(
                                "RAM {:.0}% | Swap {}. Close heavy apps or unload Ollama models to protect your SSD.",
                                snap.ram_pct,
                                format_bytes(snap.used_swap)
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
                    let unloaded = unload_all_models();
                    if unloaded > 0 {
                        let (title, msg) = match lang {
                            Lang::Tr => (
                                "ollama-guard",
                                format!("{} Ollama modeli RAM'den boşaltıldı.", unloaded),
                            ),
                            Lang::En => (
                                "ollama-guard",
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

                // enabled = true keeps text crisp white instead of faded grey on macOS
                let header_item = MenuItem::new("⚡ OLLAMA GUARD v0.3", true, None);
                let ram_item = MenuItem::new("RAM: ...", true, None);
                let swap_cpu_item = MenuItem::new("CPU / Swap: ...", true, None);
                let ssd_item = MenuItem::new("SSD: ...", true, None);
                let ollama_item = MenuItem::new("Ollama: ...", true, None);
                let unload_item = MenuItem::new(
                    match lang {
                        Lang::Tr => "⚡ Modeli RAM'den Boşalt",
                        Lang::En => "⚡ Unload Models from RAM",
                    },
                    false,
                    None,
                );
                let unload_id = unload_item.id().clone();

                let fit_submenu = Submenu::new(
                    match lang {
                        Lang::Tr => "🧠 Model Uygunluk Rehberi (Sığar mı?)",
                        Lang::En => "🧠 Model Fit Advisor",
                    },
                    true,
                );
                let fit_items: Vec<MenuItem> = (0..6)
                    .map(|_| MenuItem::new("-", true, None))
                    .collect();
                for item in &fit_items {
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
                    .map(|_| MenuItem::new("  -", true, None))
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
                        Lang::Tr => "📊 Etkinlik Monitörünü Aç",
                        Lang::En => "📊 Open Activity Monitor",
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
                let _ = menu.append(&swap_cpu_item);
                let _ = menu.append(&ssd_item);
                let _ = menu.append(&PredefinedMenuItem::separator());
                let _ = menu.append(&ollama_item);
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
                    swap_cpu_item,
                    ssd_item,
                    ollama_item,
                    unload_item,
                    unload_id,
                    fit_items,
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
        let count = unload_all_models();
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
