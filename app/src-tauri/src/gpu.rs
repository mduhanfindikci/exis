use super::*;

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub(crate) struct GpuTelemetry {
    pub(crate) model: String,
    pub(crate) utilization_pct: Option<f32>,
    pub(crate) unified_mem_bytes: Option<u64>,
    pub(crate) updated_at_epoch: Option<u64>,
}

fn is_ioreg_delim(b: u8) -> bool {
    matches!(b, b',' | b'}' | b' ' | b'\t' | b'\r' | b'\n' | b';')
}

fn extract_ioreg_number_str<'a>(raw: &'a str, key: &str) -> Option<&'a str> {
    let quoted = format!("\"{key}\"");
    let mut search_from = 0;
    while let Some(pos) = raw[search_from..].find(&quoted) {
        let after_key = &raw[search_from + pos + quoted.len()..];
        let trimmed = after_key.trim_start_matches([' ', '\t']);
        if let Some(after_eq) = trimmed.strip_prefix('=') {
            let val_start = after_eq.trim_start_matches([' ', '\t']);
            let mut end = 0;
            let bytes = val_start.as_bytes();
            while end < bytes.len() && (bytes[end].is_ascii_digit() || bytes[end] == b'.') {
                end += 1;
            }
            if end > 0 && (end == bytes.len() || is_ioreg_delim(bytes[end])) {
                return Some(&val_start[..end]);
            }
        }
        search_from += pos + quoted.len();
    }
    None
}

fn extract_ioreg_f32(raw: &str, key: &str) -> Option<f32> {
    let num = extract_ioreg_number_str(raw, key)?;
    let parsed = num.parse::<f32>().ok()?;
    if parsed.is_finite() { Some(parsed) } else { None }
}

fn extract_ioreg_u64(raw: &str, key: &str) -> Option<u64> {
    let num = extract_ioreg_number_str(raw, key)?;
    if num.contains('.') {
        return None;
    }
    num.parse::<u64>().ok()
}

pub(crate) fn parse_ioreg_gpu_output(raw: &str, updated_at_epoch: Option<u64>) -> GpuTelemetry {
    let mut model = String::new();
    for line in raw.lines() {
        if let Some(pos) = line.find("\"model\"") {
            let rest = line[pos + "\"model\"".len()..].trim_start();
            if let Some(after_eq) = rest.strip_prefix('=') {
                let cleaned = after_eq
                    .trim()
                    .trim_start_matches('<')
                    .trim_end_matches('>')
                    .trim()
                    .trim_matches('"')
                    .trim();
                if !cleaned.is_empty() && !cleaned.contains("AGX") {
                    model = cleaned.to_string();
                    break;
                }
            }
        }
    }

    let utilization_pct = extract_ioreg_f32(raw, "Device Utilization %")
        .or_else(|| extract_ioreg_f32(raw, "GPU Activity(%)"))
        .map(|v| v.clamp(0.0, 100.0));

    let unified_mem_bytes = extract_ioreg_u64(raw, "In use system memory")
        .or_else(|| extract_ioreg_u64(raw, "Alloc system memory"))
        .or_else(|| extract_ioreg_u64(raw, "VRAM,totalMB").map(|mb| mb.saturating_mul(1024 * 1024)));

    GpuTelemetry {
        model: if model.is_empty() { "Apple Silicon GPU".into() } else { model },
        utilization_pct,
        unified_mem_bytes,
        updated_at_epoch,
    }
}

fn run_ioreg_with_timeout(timeout: Duration) -> Option<String> {
    let mut child = Command::new("/usr/sbin/ioreg")
        .args(["-r", "-c", "AGXAccelerator", "-d", "1"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;

    let mut stdout = child.stdout.take()?;
    let reader = thread::spawn(move || {
        let mut buf = String::new();
        let _ = std::io::Read::read_to_string(&mut stdout, &mut buf);
        buf
    });

    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let output = reader.join().unwrap_or_default();
                return if status.success() { Some(output) } else { None };
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = reader.join();
                    return None;
                }
                thread::sleep(Duration::from_millis(15));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return None;
            }
        }
    }
}

pub(crate) fn read_apple_gpu_telemetry() -> GpuTelemetry {
    const GPU_CACHE_TTL: Duration = Duration::from_secs(5);
    static GPU_CACHE: std::sync::OnceLock<Mutex<Option<(Instant, GpuTelemetry)>>> =
        std::sync::OnceLock::new();

    let cache = GPU_CACHE.get_or_init(|| Mutex::new(None));
    let previous = {
        let guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((ts, ref cached)) = *guard {
            if ts.elapsed() < GPU_CACHE_TTL {
                return cached.clone();
            }
            Some(cached.clone())
        } else {
            None
        }
    };

    let now_epoch = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs());

    let fresh = match run_ioreg_with_timeout(Duration::from_millis(500)) {
        Some(raw) => parse_ioreg_gpu_output(&raw, now_epoch),
        None => {
            return previous.unwrap_or_else(|| GpuTelemetry {
                model: "Apple Silicon GPU".into(),
                utilization_pct: None,
                unified_mem_bytes: None,
                updated_at_epoch: None,
            });
        }
    };

    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    *guard = Some((Instant::now(), fresh.clone()));
    fresh
}
