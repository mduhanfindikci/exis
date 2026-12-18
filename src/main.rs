use colored::Colorize;
use serde::Deserialize;
use std::collections::HashMap;
use std::time::Duration;
use sysinfo::System;

#[derive(Deserialize, Default)]
struct OllamaPsResponse {
    #[serde(default)]
    models: Vec<OllamaModel>,
}

#[derive(Deserialize, Default)]
struct OllamaModel {
    #[serde(default)]
    name: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    size_vram: u64,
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

fn fetch_ollama_models() -> Result<Vec<OllamaModel>, String> {
    let resp = ureq::get("http://127.0.0.1:11434/api/ps")
        .timeout(Duration::from_secs(2))
        .call()
        .map_err(|e| e.to_string())?;

    let body = resp.into_string().map_err(|e| e.to_string())?;
    let parsed: OllamaPsResponse = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    Ok(parsed.models)
}

fn main() {
    let mut sys = System::new_all();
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

    println!("\n{}", "=== OLLAMA GUARD (macOS Bellek & Yerel AI Takibi) ===".cyan().bold());

    // 1. RAM ve Swap Durumu
    println!("\n{}", "[Sistem Belleği]".bold());
    println!(
        "  RAM  : {} / {} ({:.1}% dolu) | Boşta: {}",
        format_bytes(used_mem).bold(),
        format_bytes(total_mem),
        ram_pct,
        format_bytes(avail_mem).green()
    );
    println!(
        "  Swap : {} / {}",
        format_bytes(used_swap).bold(),
        format_bytes(total_swap)
    );

    // 2. Yerel Ollama Durumu
    println!("\n{}", "[Yerel Ollama Servisi]".bold());
    match fetch_ollama_models() {
        Ok(models) if models.is_empty() => {
            println!("  {} Servis aktif, şu an RAM'de yüklü model yok.", "●".green());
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
            println!("  {} Ollama servisi kapalı (açmak için: open -a Ollama)", "●".yellow());
        }
    }

    // 3. En Çok RAM Tüketen 5 Uygulama (Aynı isimli süreçler toplanır)
    let mut proc_totals: HashMap<String, u64> = HashMap::new();
    for process in sys.processes().values() {
        let name = process.name().to_string_lossy().into_owned();
        *proc_totals.entry(name).or_insert(0) += process.memory();
    }

    let mut top_procs: Vec<(String, u64)> = proc_totals.into_iter().collect();
    top_procs.sort_by(|a, b| b.1.cmp(&a.1));

    println!("\n{}", "[En Çok RAM Kullanan 5 Uygulama]".bold());
    for (idx, (name, mem)) in top_procs.iter().take(5).enumerate() {
        println!("  {}. {:<32} {}", idx + 1, name, format_bytes(*mem).yellow());
    }

    // 4. Durum Değerlendirmesi
    println!("\n{}", "[Durum Değerlendirmesi]".bold());
    if swap_gb >= 2.0 || ram_pct >= 88.0 {
        println!(
            "  {} RAM sınıra dayandı veya SSD swap yüksek. Büyük model açmadan önce ağır uygulamaları kapat.",
            "KRİTİK:".red().bold()
        );
    } else if swap_gb >= 0.5 || ram_pct >= 72.0 {
        println!(
            "  {} Bellek yoğun. 12B model açarken arka plandaki tarayıcı sekmelerini azaltman önerilir.",
            "DİKKAT:".yellow().bold()
        );
    } else {
        println!(
            "  {} Sistem ferah. Yerel yapay zeka modeli çalıştırmak için uygun.",
            "RAHAT:".green().bold()
        );
    }
    println!();
}
