use colored::Colorize;
use serde::Deserialize;
use std::collections::HashMap;
use std::thread;
use std::time::Duration;
use sysinfo::System;
use tao::event::{Event, StartCause};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
#[cfg(target_os = "macos")]
use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{TrayIcon, TrayIconBuilder};

#[derive(Deserialize, Default)]
struct OllamaPsResponse {
    #[serde(default)]
    models: Vec<OllamaModel>,
}

#[derive(Deserialize, Default, Debug)]
struct OllamaModel {
    #[serde(default)]
    name: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    size_vram: u64,
}

#[derive(Debug)]
enum HealthLevel {
    Rahat,
    Dikkat,
    Kritik,
}

#[derive(Debug)]
struct SystemSnapshot {
    total_mem: u64,
    used_mem: u64,
    avail_mem: u64,
    used_swap: u64,
    total_swap: u64,
    ram_pct: f64,
    ollama: Result<Vec<OllamaModel>, String>,
    top_procs: Vec<(String, u64)>,
    health: HealthLevel,
}

#[derive(Debug)]
enum UiEvent {
    Snapshot(SystemSnapshot),
    Menu(MenuEvent),
}

struct TrayUi {
    tray_icon: TrayIcon,
    ram_item: MenuItem,
    swap_item: MenuItem,
    ollama_item: MenuItem,
    top_items: Vec<MenuItem>,
    status_item: MenuItem,
    quit_id: MenuId,
}

impl TrayUi {
    fn update(&self, snap: &SystemSnapshot) {
        let dot = match snap.health {
            HealthLevel::Rahat => "🟢",
            HealthLevel::Dikkat => "🟡",
            HealthLevel::Kritik => "🔴",
        };

        let ai_badge = match &snap.ollama {
            Ok(models) if !models.is_empty() => format!(" · {} AI", models.len()),
            _ => String::new(),
        };

        let title = format!("{} {:.0}%{}", dot, snap.ram_pct, ai_badge);
        self.tray_icon.set_title(Some(&title));

        self.ram_item.set_text(format!(
            "RAM: {} / {} ({:.1}%) | Boşta: {}",
            format_bytes(snap.used_mem),
            format_bytes(snap.total_mem),
            snap.ram_pct,
            format_bytes(snap.avail_mem)
        ));

        self.swap_item.set_text(format!(
            "Swap: {} / {}",
            format_bytes(snap.used_swap),
            format_bytes(snap.total_swap)
        ));

        let ollama_text = match &snap.ollama {
            Ok(models) if models.is_empty() => "Ollama: Aktif (yüklü model yok)".to_string(),
            Ok(models) => {
                let list: Vec<String> = models
                    .iter()
                    .map(|m| format!("{} ({})", m.name, format_bytes(m.size)))
                    .collect();
                format!("Ollama: {}", list.join(", "))
            }
            Err(_) => "Ollama: Kapalı".to_string(),
        };
        self.ollama_item.set_text(ollama_text);

        for (i, item) in self.top_items.iter().enumerate() {
            if let Some((name, mem)) = snap.top_procs.get(i) {
                item.set_text(format!(
                    "  {}. {} — {}",
                    i + 1,
                    truncate_name(name, 28),
                    format_bytes(*mem)
                ));
            } else {
                item.set_text("  -");
            }
        }

        let status_text = match snap.health {
            HealthLevel::Rahat => "Durum: RAHAT (Her 3 sn otomatik yenilenir)",
            HealthLevel::Dikkat => "Durum: DİKKAT — Bellek yoğun",
            HealthLevel::Kritik => "Durum: KRİTİK — Ağır uygulamaları kapat",
        };
        self.status_item.set_text(status_text);
    }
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

fn fetch_ollama_models() -> Result<Vec<OllamaModel>, String> {
    let resp = ureq::get("http://127.0.0.1:11434/api/ps")
        .timeout(Duration::from_secs(1))
        .call()
        .map_err(|e| e.to_string())?;

    let body = resp.into_string().map_err(|e| e.to_string())?;
    let parsed: OllamaPsResponse = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    Ok(parsed.models)
}

fn collect_snapshot(sys: &mut System) -> SystemSnapshot {
    sys.refresh_all();

    let total_mem = sys.total_memory();
    let used_mem = sys.used_memory();
    let avail_mem = sys.available_memory();
    let used_swap = sys.used_swap();
    let total_swap = sys.total_swap();

    let ram_pct = if total_mem > 0 {
        (used_mem as f64 / total_mem as f64) * 100.0
    } else {
        0.0
    };
    let swap_gb = used_swap as f64 / (1024.0 * 1024.0 * 1024.0);

    let mut proc_totals: HashMap<String, u64> = HashMap::new();
    for process in sys.processes().values() {
        let name = process.name().to_string_lossy().into_owned();
        if name.to_lowercase().contains("gemini") {
            continue;
        }
        *proc_totals.entry(name).or_insert(0) += process.memory();
    }

    let mut top_procs: Vec<(String, u64)> = proc_totals.into_iter().collect();
    top_procs.sort_by(|a, b| b.1.cmp(&a.1));
    top_procs.truncate(5);

    let health = if swap_gb >= 2.0 || ram_pct >= 88.0 {
        HealthLevel::Kritik
    } else if swap_gb >= 0.5 || ram_pct >= 72.0 {
        HealthLevel::Dikkat
    } else {
        HealthLevel::Rahat
    };

    SystemSnapshot {
        total_mem,
        used_mem,
        avail_mem,
        used_swap,
        total_swap,
        ram_pct,
        ollama: fetch_ollama_models(),
        top_procs,
        health,
    }
}

fn print_cli(snap: &SystemSnapshot) {
    println!(
        "\n{}",
        "=== OLLAMA GUARD (macOS Bellek & Yerel AI Takibi) ==="
            .cyan()
            .bold()
    );

    println!("\n{}", "[Sistem Belleği]".bold());
    println!(
        "  RAM  : {} / {} ({:.1}% dolu) | Boşta: {}",
        format_bytes(snap.used_mem).bold(),
        format_bytes(snap.total_mem),
        snap.ram_pct,
        format_bytes(snap.avail_mem).green()
    );
    println!(
        "  Swap : {} / {}",
        format_bytes(snap.used_swap).bold(),
        format_bytes(snap.total_swap)
    );

    println!("\n{}", "[Yerel Ollama Servisi]".bold());
    match &snap.ollama {
        Ok(models) if models.is_empty() => {
            println!(
                "  {} Servis aktif, şu an RAM'de yüklü model yok.",
                "●".green()
            );
        }
        Ok(models) => {
            for m in models {
                println!(
                    "  {} {} -> Toplam: {} (GPU/VRAM: {})",
                    "●".green(),
                    m.name.cyan().bold(),
                    format_bytes(m.size),
                    format_bytes(m.size_vram)
                );
            }
        }
        Err(_) => {
            println!(
                "  {} Ollama servisi kapalı (açmak için: open -a Ollama)",
                "●".yellow()
            );
        }
    }

    println!("\n{}", "[En Çok RAM Kullanan 5 Uygulama]".bold());
    for (idx, (name, mem)) in snap.top_procs.iter().enumerate() {
        println!(
            "  {}. {:<32} {}",
            idx + 1,
            truncate_name(name, 30),
            format_bytes(*mem).yellow()
        );
    }

    println!("\n{}", "[Durum Değerlendirmesi]".bold());
    match snap.health {
        HealthLevel::Kritik => println!(
            "  {} RAM sınıra dayandı veya SSD swap yüksek. Büyük model açmadan önce ağır uygulamaları kapat.",
            "KRİTİK:".red().bold()
        ),
        HealthLevel::Dikkat => println!(
            "  {} Bellek yoğun. 12B model açarken arka plandaki tarayıcı sekmelerini azaltman önerilir.",
            "DİKKAT:".yellow().bold()
        ),
        HealthLevel::Rahat => println!(
            "  {} Sistem ferah. Yerel yapay zeka modeli çalıştırmak için uygun.",
            "RAHAT:".green().bold()
        ),
    }
    println!();
}

fn run_menubar() {
    let mut event_loop = EventLoopBuilder::<UiEvent>::with_user_event().build();
    #[cfg(target_os = "macos")]
    event_loop.set_activation_policy(ActivationPolicy::Accessory);

    let proxy = event_loop.create_proxy();
    let menu_proxy = proxy.clone();
    MenuEvent::set_event_handler(Some(move |event| {
        let _ = menu_proxy.send_event(UiEvent::Menu(event));
    }));

    let mut ui: Option<TrayUi> = None;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::NewEvents(StartCause::Init) => {
                let menu = Menu::new();
                let ram_item = MenuItem::new("RAM: hesaplanıyor...", false, None);
                let swap_item = MenuItem::new("Swap: hesaplanıyor...", false, None);
                let ollama_item = MenuItem::new("Ollama: kontrol ediliyor...", false, None);
                let top_header = MenuItem::new("En Çok RAM Kullananlar:", false, None);
                let top_items: Vec<MenuItem> = (0..5)
                    .map(|_| MenuItem::new("  -", false, None))
                    .collect();
                let status_item = MenuItem::new("Durum: yükleniyor...", false, None);
                let quit_item = MenuItem::new("Çıkış", true, None);
                let quit_id = quit_item.id().clone();

                let _ = menu.append(&ram_item);
                let _ = menu.append(&swap_item);
                let _ = menu.append(&PredefinedMenuItem::separator());
                let _ = menu.append(&ollama_item);
                let _ = menu.append(&PredefinedMenuItem::separator());
                let _ = menu.append(&top_header);
                for item in &top_items {
                    let _ = menu.append(item);
                }
                let _ = menu.append(&PredefinedMenuItem::separator());
                let _ = menu.append(&status_item);
                let _ = menu.append(&PredefinedMenuItem::separator());
                let _ = menu.append(&quit_item);

                let tray_icon = TrayIconBuilder::new()
                    .with_menu(Box::new(menu))
                    .with_title("⚡ ...")
                    .build()
                    .expect("Menü çubuğu simgesi oluşturulamadı");

                ui = Some(TrayUi {
                    tray_icon,
                    ram_item,
                    swap_item,
                    ollama_item,
                    top_items,
                    status_item,
                    quit_id,
                });

                let thread_proxy = proxy.clone();
                thread::spawn(move || {
                    let mut sys = System::new_all();
                    loop {
                        let snap = collect_snapshot(&mut sys);
                        if thread_proxy.send_event(UiEvent::Snapshot(snap)).is_err() {
                            break;
                        }
                        thread::sleep(Duration::from_secs(3));
                    }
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
                    }
                }
            }
            _ => {}
        }
    });
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.iter().any(|a| a == "--bar" || a == "--menubar") {
        run_menubar();
        return;
    }

    let mut sys = System::new_all();

    if args.iter().any(|a| a == "--watch" || a == "-w") {
        loop {
            print!("\x1B[2J\x1B[1;1H");
            let snap = collect_snapshot(&mut sys);
            print_cli(&snap);
            println!("{}", "Canlı takip (her 2 sn yenilenir) — çıkmak için Ctrl+C".dimmed());
            thread::sleep(Duration::from_secs(2));
        }
    } else {
        let snap = collect_snapshot(&mut sys);
        print_cli(&snap);
    }
}
