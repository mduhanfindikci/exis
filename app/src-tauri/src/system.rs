use super::*;

// ==================== SYSTEM TELEMETRY & APP CLEANER ====================

#[cfg(test)]
pub(crate) fn parse_mem_pressure(raw: &str) -> &'static str {
    match raw.trim() {
        "4" => "Kritik",
        "2" => "Uyarı",
        "1" => "Normal",
        _ => "Bilinmiyor",
    }
}

pub(crate) fn read_sysctl(key: &str) -> String {
    Command::new("/usr/sbin/sysctl")
        .args(["-n", key])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

pub(crate) fn read_mem_pressure_level() -> &'static str {
    match exis_macos::read_memory_pressure_level() {
        Metric::Value(4) => "Kritik",
        Metric::Value(2) => "Uyarı",
        Metric::Value(1) => "Normal",
        _ => "Bilinmiyor",
    }
}

pub(crate) fn read_gpu_wired_limit_mb() -> u64 {
    static WIRED_MB: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *WIRED_MB.get_or_init(|| {
        if let Some(val) = exis_macos::read_sysctl_u32(c"iogpu.wired_limit_mb") {
            return u64::from(val);
        }
        read_sysctl("iogpu.wired_limit_mb")
            .parse::<u64>()
            .unwrap_or(0)
    })
}

pub(crate) fn read_os_version() -> String {
    static OS_VER: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    OS_VER
        .get_or_init(|| {
            let ver = Command::new("/usr/bin/sw_vers")
                .args(["-productVersion"])
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .unwrap_or_else(|| "macOS".into());
            format!("macOS {}", ver)
        })
        .clone()
}

pub(crate) fn read_model_id() -> String {
    static MODEL_ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    MODEL_ID.get_or_init(|| read_sysctl("hw.model")).clone()
}

pub(crate) fn is_system_process(raw: &str) -> bool {
    let l = raw.to_ascii_lowercase();
    if l.starts_with("com.apple.") {
        return true;
    }
    const SYS_EXACT: &[&str] = &[
        "mtlcompilerservice",
        "applespell",
        "mdworker",
        "mdworker_shared",
        "mds",
        "mds_stores",
        "mdsync",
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
        "iconservicesagent",
        "iconservicesd",
        "bird",
        "photolibraryd",
        "mediaanalysisd",
        "assistantd",
        "siri",
        "sirittsd",
        "siriactionsd",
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
        "wallpaperagent",
        "wallpaperimageextension",
        "wallpapervideoextension",
        "corespotlightd",
        "screencaptureui",
        "intelligenceplatformd",
        "triald",
        "contextstored",
        "routined",
        "suggestd",
        "knowledge-agent",
        "exis",
        "localai-guard",
        "finder",
    ];
    SYS_EXACT.contains(&l.as_str())
}

pub(crate) fn app_name_from_bundle_id(bundle_id: &str) -> Option<&'static str> {
    match bundle_id.trim().to_ascii_lowercase().as_str() {
        "com.microsoft.vscode" | "com.microsoft.vscodeinsiders" => Some("Visual Studio Code"),
        "com.google.chrome" | "com.google.chrome.canary" => Some("Google Chrome"),
        "com.apple.safari" => Some("Safari"),
        "company.thebrowser.browser" => Some("Arc"),
        "com.brave.browser" => Some("Brave Browser"),
        "org.mozilla.firefox" => Some("Firefox"),
        "com.tinyspeck.slackmacgap" => Some("Slack"),
        "com.hnc.discord" => Some("Discord"),
        "com.spotify.client" => Some("Spotify"),
        "ru.keepcoder.telegram" | "org.telegram.desktop" => Some("Telegram"),
        "net.whatsapp.whatsapp" | "desktop.whatsapp" => Some("WhatsApp"),
        "com.todesktop.230313mzl4w4u92" => Some("Cursor"),
        "notion.id" => Some("Notion"),
        "com.figma.desktop" => Some("Figma"),
        "com.microsoft.teams" | "com.microsoft.teams2" => Some("Microsoft Teams"),
        "us.zoom.xos" => Some("Zoom"),
        "com.apple.mail" => Some("Mail"),
        "com.apple.mobilesms" => Some("Messages"),
        "com.apple.music" => Some("Music"),
        "com.apple.photos" => Some("Photos"),
        "com.apple.preview" => Some("Preview"),
        "com.electron.ollama" | "ai.ollama.ollama" => Some("Ollama"),
        "ai.elementlabs.lmstudio" => Some("LM Studio"),
        _ => None,
    }
}

pub(crate) fn outermost_app_bundle(exe: &Path) -> Option<PathBuf> {
    let mut current = PathBuf::new();
    for comp in exe.components() {
        current.push(comp);
        if current.extension().and_then(|e| e.to_str()) == Some("app") {
            return Some(current);
        }
    }
    None
}

pub(crate) fn extract_plist_string_value(xml: &str, key: &str) -> Option<String> {
    let needle = format!("<key>{key}</key>");
    let pos = xml.find(&needle)?;
    let after_key = &xml[pos + needle.len()..];
    let start_tag = after_key.find("<string>")?;
    let val_start = &after_key[start_tag + "<string>".len()..];
    let end_tag = val_start.find("</string>")?;
    let val = val_start[..end_tag].trim();
    if val.is_empty() {
        None
    } else {
        Some(val.to_string())
    }
}

#[derive(Clone, Default)]
struct BundleMeta {
    bundle_id: Option<String>,
    display_name: Option<String>,
}

fn read_app_bundle_meta(bundle_path: &Path) -> BundleMeta {
    static BUNDLE_CACHE: std::sync::OnceLock<Mutex<HashMap<PathBuf, BundleMeta>>> =
        std::sync::OnceLock::new();
    let cache = BUNDLE_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(cached) = cache
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(bundle_path)
        .cloned()
    {
        return cached;
    }

    let info_plist = bundle_path.join("Contents/Info.plist");
    let xml = match fs::read(&info_plist) {
        Ok(bytes) if bytes.starts_with(b"bplist") => Command::new("/usr/bin/plutil")
            .args(["-convert", "xml1", "-o", "-", &info_plist.to_string_lossy()])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default(),
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(_) => String::new(),
    };

    let bundle_id = extract_plist_string_value(&xml, "CFBundleIdentifier");
    let display_name = extract_plist_string_value(&xml, "CFBundleDisplayName")
        .or_else(|| extract_plist_string_value(&xml, "CFBundleName"))
        .or_else(|| {
            bundle_path
                .file_stem()
                .and_then(|s| s.to_str())
                .map(str::to_string)
        });

    let meta = BundleMeta {
        bundle_id,
        display_name,
    };
    cache
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(bundle_path.to_path_buf(), meta.clone());
    meta
}

pub(crate) fn group_app_name_with_bundle(
    raw: &str,
    bundle_id: Option<&str>,
    bundle_name: Option<&str>,
) -> String {
    if let Some(bid) = bundle_id {
        if let Some(mapped) = app_name_from_bundle_id(bid) {
            return mapped.into();
        }
    }
    if raw == "Electron" || raw.starts_with("Electron ") {
        if let Some(name) = bundle_name.filter(|s| !s.trim().is_empty()) {
            return name.into();
        }
        return "Electron".into();
    }
    group_app_name(raw)
}

pub(crate) fn resolve_process_app_name(raw: &str, exe: Option<&Path>) -> String {
    if let Some(bundle_path) = exe.and_then(outermost_app_bundle) {
        let meta = read_app_bundle_meta(&bundle_path);
        return group_app_name_with_bundle(
            raw,
            meta.bundle_id.as_deref(),
            meta.display_name.as_deref(),
        );
    }
    group_app_name_with_bundle(raw, None, None)
}

pub(crate) fn group_app_name(raw: &str) -> String {
    if raw.starts_with("Google Chrome") {
        return "Google Chrome".into();
    }
    if raw.starts_with("Code Helper") || raw.starts_with("Visual Studio Code") {
        return "Visual Studio Code".into();
    }
    // Never map com.apple.WebKit to Safari (prevents ghost Safari entries!)
    if raw == "Safari" || raw.starts_with("Safari ") {
        return "Safari".into();
    }
    if raw.eq_ignore_ascii_case("ollama") || raw.starts_with("Ollama") {
        return "Ollama".into();
    }
    if raw.starts_with("LM Studio") {
        return "LM Studio".into();
    }
    if raw.starts_with("Cursor") {
        return "Cursor".into();
    }
    if raw.starts_with("Slack") {
        return "Slack".into();
    }
    if raw.starts_with("Discord") {
        return "Discord".into();
    }
    if raw.starts_with("Spotify") {
        return "Spotify".into();
    }
    if raw.starts_with("Brave Browser") {
        return "Brave Browser".into();
    }
    if raw.starts_with("Firefox") || raw.starts_with("plugin-container") {
        return "Firefox".into();
    }
    if raw.starts_with("Arc") && (raw == "Arc" || raw.starts_with("Arc Helper")) {
        return "Arc".into();
    }
    if raw.starts_with("Telegram") {
        return "Telegram".into();
    }
    if raw.starts_with("WhatsApp") {
        return "WhatsApp".into();
    }
    if raw.starts_with("Notion") {
        return "Notion".into();
    }
    if raw.starts_with("Figma") {
        return "Figma".into();
    }
    if raw.contains(" Helper") {
        if let Some(base) = raw.split(" Helper").next() {
            let trimmed = base.trim();
            if !trimmed.is_empty() {
                return trimmed.into();
            }
        }
    }
    raw.into()
}

pub(crate) fn canonical_closable_app(name: &str) -> Option<&'static str> {
    const CLOSABLE: &[&str] = &[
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
    CLOSABLE
        .iter()
        .copied()
        .find(|a| a.eq_ignore_ascii_case(name))
}

pub(crate) fn is_safely_closable_app(name: &str) -> bool {
    canonical_closable_app(name).is_some()
}

pub(crate) fn quit_gui_app(app_name: &str) -> bool {
    let Some(canonical) = canonical_closable_app(app_name) else {
        return false;
    };
    let script = format!("tell application \"{canonical}\" to quit");
    Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub(crate) fn fmt_bytes_short(bytes: u64) -> String {
    let gb = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    if gb >= 1.0 {
        format!("{:.1} GB", gb)
    } else {
        format!("{:.0} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

pub(crate) fn launch_agent_path() -> PathBuf {
    exis_macos::ExisPaths::current()
        .map(|p| p.launch_agent_plist)
        .unwrap_or_else(|| PathBuf::from("Library/LaunchAgents/com.mduhanfindikci.exis.plist"))
}

pub(crate) fn is_service_disabled_in_launchctl(output: &str, label: &str) -> bool {
    let needle = format!("\"{label}\"");
    output.lines().any(|line| {
        if !line.contains(&needle) {
            return false;
        }
        let lower = line.to_ascii_lowercase();
        lower.contains("=> disabled") || lower.contains("=> true")
    })
}

static LAUNCH_AT_LOGIN_CACHE: std::sync::OnceLock<Mutex<Option<(Instant, bool)>>> =
    std::sync::OnceLock::new();

pub(crate) fn invalidate_launch_at_login_cache() {
    let cache = LAUNCH_AT_LOGIN_CACHE.get_or_init(|| Mutex::new(None));
    *cache.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

pub(crate) fn is_launch_at_login_cached(force: bool) -> bool {
    const TTL: Duration = Duration::from_secs(15);
    let cache = LAUNCH_AT_LOGIN_CACHE.get_or_init(|| Mutex::new(None));
    if !force {
        let guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((ts, val)) = *guard {
            if ts.elapsed() < TTL {
                return val;
            }
        }
    }
    let val = is_launch_at_login();
    *cache.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), val));
    val
}

pub(crate) fn is_launch_at_login() -> bool {
    if !launch_agent_path().exists() {
        return false;
    }
    let uid = current_uid();
    let domain = format!("gui/{uid}");
    match Command::new("/bin/launchctl")
        .args(["print-disabled", &domain])
        .output()
    {
        Ok(out) if out.status.success() => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            !is_service_disabled_in_launchctl(&stdout, "com.mduhanfindikci.exis")
        }
        _ => true,
    }
}

pub(crate) fn xml_escape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

pub(crate) fn set_launch_at_login_impl(enable: bool) {
    invalidate_launch_at_login_cache();
    let plist = launch_agent_path();
    let uid = current_uid();
    let domain = format!("gui/{}", uid);
    let _ = Command::new("/bin/launchctl")
        .args(["bootout", &domain, &plist.to_string_lossy()])
        .output();
    if !enable {
        let _ = fs::remove_file(&plist);
        return;
    }
    let app_bin = PathBuf::from("/Applications/EXIS.app/Contents/MacOS/exis");
    let exe_path = if app_bin.exists() {
        app_bin
    } else {
        std::env::current_exe().unwrap_or(app_bin)
    };
    if let Some(parent) = plist.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let escaped_exe = xml_escape(&exe_path.to_string_lossy());
    let content = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n    <key>Label</key>\n    <string>com.mduhanfindikci.exis</string>\n    <key>ProgramArguments</key>\n    <array>\n        <string>{escaped_exe}</string>\n    </array>\n    <key>RunAtLoad</key>\n    <true/>\n</dict>\n</plist>\n"
    );
    let tmp = plist.with_extension(format!("plist.tmp.{}", std::process::id()));
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        opts.mode(0o644);
    }
    if let Ok(mut f) = opts.open(&tmp) {
        if f.write_all(content.as_bytes())
            .and_then(|_| f.sync_all())
            .is_ok()
        {
            drop(f);
            if fs::rename(&tmp, &plist).is_err() {
                let _ = fs::remove_file(&tmp);
            }
        } else {
            let _ = fs::remove_file(&tmp);
        }
    }
}

pub(crate) fn unload_ollama_impl() -> usize {
    let Ok(models) = fetch_ollama_loaded() else {
        return 0;
    };
    let mut count = 0;
    for m in models {
        let payload = serde_json::json!({ "model": m.name, "keep_alive": 0 }).to_string();
        if local_http_agent(Duration::from_secs(3))
            .post("http://127.0.0.1:11434/api/generate")
            .header("Content-Type", "application/json")
            .send(payload.as_str())
            .is_ok()
        {
            count += 1;
        }
    }
    count
}

static ROOT_DISK_CACHE: std::sync::OnceLock<Mutex<Option<(Instant, u64, u64)>>> =
    std::sync::OnceLock::new();

fn read_root_disk_space(force: bool) -> (u64, u64) {
    const TTL: Duration = Duration::from_secs(10);
    let cache = ROOT_DISK_CACHE.get_or_init(|| Mutex::new(None));
    if !force {
        let guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((ts, avail, total)) = *guard {
            if ts.elapsed() < TTL {
                return (avail, total);
            }
        }
    }
    let disks = Disks::new_with_refreshed_list_specifics(
        sysinfo::DiskRefreshKind::nothing().with_storage(),
    )
    .ok();
    let (mut ssd_avail, mut ssd_total) = (0u64, 0u64);
    for d in disks.iter().flat_map(|ds| ds.iter()) {
        if d.mount_point() == Path::new("/") {
            ssd_avail = d.available_space();
            ssd_total = d.total_space();
            break;
        }
    }
    *cache.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), ssd_avail, ssd_total));
    (ssd_avail, ssd_total)
}

pub(crate) fn collect_snapshot_with_options(
    cfg: &AppConfig,
    safety_override: bool,
    ai_boost_active: bool,
    thermal_state: String,
    force_refresh: bool,
) -> SystemSnapshot {
    use sysinfo::{CpuRefreshKind, ProcessRefreshKind, ProcessesToUpdate, RefreshKind, UpdateKind};

    static SNAPSHOT_SYS: std::sync::OnceLock<Mutex<Option<System>>> = std::sync::OnceLock::new();
    static CHIP_NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();

    // Single authoritative RAM source of truth (`exis-macos::vm_stats` + `exis-core::memory::compute_memory`)
    let memory_metric = exis_macos::read_system_memory();
    let (total_mem, used_mem, avail_mem, used_swap, total_swap, ram_pct) =
        match memory_metric.value() {
            Some(m) => (
                m.total_bytes,
                m.used_bytes,
                m.available_bytes,
                m.swap_used_bytes,
                m.swap_total_bytes,
                m.used_pct,
            ),
            None => (0, 0, 0, 0, 0, 0.0),
        };

    let (
        cpu_pct,
        chip_name,
        proc_totals,
        cleanable_totals,
        lm_studio_proc,
        llama_cpp_mem,
        mlx_mem,
        jan_mem,
        comfy_mem,
    ) = {
        let sys_mutex = SNAPSHOT_SYS.get_or_init(|| Mutex::new(None));
        let mut sys_guard = sys_mutex.lock().unwrap_or_else(|e| e.into_inner());
        let proc_kind = ProcessRefreshKind::nothing()
            .with_memory()
            .with_cmd(UpdateKind::OnlyIfNotSet)
            .with_exe(UpdateKind::OnlyIfNotSet);
        if sys_guard.is_none() {
            let init_kind = RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::everything())
                .with_processes(proc_kind);
            if let Ok(mut s) = System::new_with_specifics(init_kind) {
                thread::sleep(Duration::from_millis(120));
                s.refresh_cpu_usage();
                *sys_guard = Some(s);
            }
        } else if let Some(s) = sys_guard.as_mut() {
            s.refresh_cpu_usage();
            s.refresh_processes_specifics(ProcessesToUpdate::All, true, proc_kind);
        }

        let cpu_pct = sys_guard.as_ref().map_or(0.0, System::global_cpu_usage);
        let chip_name = CHIP_NAME
            .get_or_init(|| {
                exis_macos::read_sysctl_string(c"machdep.cpu.brand_string")
                    .or_else(|| {
                        sys_guard
                            .as_ref()
                            .and_then(|s| s.cpus().first())
                            .map(|c| c.brand().trim().to_string())
                            .filter(|s| !s.is_empty())
                    })
                    .unwrap_or_else(|| "Apple Silicon".into())
            })
            .clone();

        // Track exact running GUI apps to guarantee no ghost buttons
        let mut proc_totals: HashMap<String, u64> = HashMap::new();
        let mut cleanable_totals: HashMap<String, u64> = HashMap::new();
        let mut lm_studio_proc = false;
        let mut llama_cpp_mem = 0u64;
        let mut mlx_mem = 0u64;
        let mut jan_mem = 0u64;
        let mut comfy_mem = 0u64;

        for proc_info in sys_guard.iter().flat_map(|s| s.processes().values()) {
            let raw_name = proc_info.name().to_string_lossy().into_owned();
            let lower = raw_name.to_lowercase();
            let mem = proc_info.memory();

            if lower.contains("lm studio") || lower == "lms" {
                lm_studio_proc = true;
            }
            if lower.contains("llama-server")
                || lower.contains("llama-cli")
                || lower.contains("llama.cpp")
            {
                llama_cpp_mem += mem;
            }
            if lower == "jan" || lower.contains("cortex") {
                jan_mem += mem;
            }
            let mut is_mlx = false;
            let mut is_comfy = false;
            for arg in proc_info.cmd() {
                let a = arg.to_string_lossy();
                if !is_mlx
                    && (a.contains("mlx_lm")
                        || a.contains("mlx.server")
                        || a.to_ascii_lowercase().contains("mlx_lm")
                        || a.to_ascii_lowercase().contains("mlx.server"))
                {
                    is_mlx = true;
                }
                if !is_comfy && a.to_ascii_lowercase().contains("comfyui") {
                    is_comfy = true;
                }
            }
            if is_mlx {
                mlx_mem += mem;
            }
            if is_comfy {
                comfy_mem += mem;
            }

            if cfg.hide_system_procs && is_system_process(&raw_name) {
                continue;
            }
            let grouped = resolve_process_app_name(&raw_name, proc_info.exe());
            *proc_totals.entry(grouped.clone()).or_insert(0) += mem;
            if is_safely_closable_app(&grouped) {
                *cleanable_totals.entry(grouped).or_insert(0) += mem;
            }
        }

        (
            cpu_pct,
            chip_name,
            proc_totals,
            cleanable_totals,
            lm_studio_proc,
            llama_cpp_mem,
            mlx_mem,
            jan_mem,
            comfy_mem,
        )
    }; // SNAPSHOT_SYS mutex released immediately (~3ms) before I/O, SMC, GPU, ports & HTTP

    let gpu_telemetry = read_apple_gpu_telemetry();
    let metal_info = exis_macos::read_metal_gpu_info();
    let model_id = read_model_id();
    let os_version = read_os_version();
    let (ssd_avail, ssd_total) = read_root_disk_space(force_refresh);
    let mem_pressure = read_mem_pressure_level().to_string();

    let gpu_budget_metric = match metal_info.recommended_max_working_set_bytes {
        Metric::Value(bytes) => Metric::Value(bytes),
        other => {
            let wired_mb = read_gpu_wired_limit_mb();
            if wired_mb > 0 {
                Metric::Value(wired_mb.saturating_mul(1024 * 1024))
            } else {
                other
            }
        }
    };
    let gpu_limit_gb = gpu_budget_metric
        .copied_value()
        .map(|b| b as f64 / (1024.0 * 1024.0 * 1024.0));
    let gpu_model = metal_info
        .device_name
        .into_value()
        .unwrap_or(gpu_telemetry.model);
    let gpu_utilization_metric = match gpu_telemetry.utilization_pct {
        Some(v) => Metric::Value(v),
        None => Metric::Unavailable("AGXAccelerator GPU kullanım metriği okunamadı".into()),
    };
    let gpu_unified_mem_metric = match gpu_telemetry.unified_mem_bytes {
        Some(v) => Metric::Value(v),
        None => Metric::Unavailable("AGXAccelerator birleşik GPU belleği okunamadı".into()),
    };

    let hw = if force_refresh {
        mac_hw::refresh_and_cache_hw()
    } else {
        mac_hw::read_cached_hw_or_live(Duration::from_secs(2))
    };
    let sensors = hw.sensors;
    let fans = hw.fans;
    let thermal_capabilities = hw.capabilities;

    let cpu_temp_c = sensors
        .iter()
        .find(|s| s.name == "CPU Core Average")
        .and_then(|s| s.temp_c.copied_value())
        .or_else(|| {
            sensors
                .iter()
                .find(|s| s.category == "CPU")
                .and_then(|s| s.temp_c.copied_value())
        });
    let gpu_temp_c = sensors
        .iter()
        .find(|s| s.name == "GPU Cluster Average")
        .and_then(|s| s.temp_c.copied_value())
        .or_else(|| {
            sensors
                .iter()
                .find(|s| s.category == "GPU")
                .and_then(|s| s.temp_c.copied_value())
        });
    let ssd_temp_c = sensors
        .iter()
        .find(|s| s.category == "Disk Sürücüleri")
        .and_then(|s| s.temp_c.copied_value());

    let cpu_temp_metric = match cpu_temp_c {
        Some(v) => Metric::Value(v),
        None => Metric::Unavailable("CPU sıcaklık sensörü okunamadı".into()),
    };
    let gpu_temp_metric = match gpu_temp_c {
        Some(v) => Metric::Value(v),
        None => Metric::Unavailable("GPU sıcaklık sensörü okunamadı".into()),
    };
    let ssd_temp_metric = match ssd_temp_c {
        Some(v) => Metric::Value(v),
        None => Metric::Unavailable("NVMe SSD sıcaklık sensörü okunamadı".into()),
    };
    let primary_fan_rpm_metric = exis_core::thermal::primary_fan_rpm_metric(&fans);

    let mut top_vec: Vec<(String, u64)> = proc_totals.into_iter().collect();
    top_vec.sort_by_key(|a| std::cmp::Reverse(a.1));
    top_vec.truncate(6);
    let top_procs = top_vec
        .into_iter()
        .map(|(name, mem_bytes)| ProcessEntry {
            can_close: is_safely_closable_app(&name),
            name,
            mem_bytes,
        })
        .collect();

    let mut clean_vec: Vec<(String, u64)> = cleanable_totals
        .into_iter()
        .filter(|(_, m)| *m >= 50 * 1024 * 1024)
        .collect();
    clean_vec.sort_by_key(|a| std::cmp::Reverse(a.1));
    let cleanable_apps = clean_vec
        .into_iter()
        .map(|(name, mem_bytes)| ProcessEntry {
            name,
            mem_bytes,
            can_close: true,
        })
        .collect();

    let ports = probe_ai_ports_parallel();
    let ollama_port_open = ports.iter().any(|p| p.port == 11434 && p.open);
    let lm_port_open = ports.iter().any(|p| p.port == 1234 && p.open);

    let mut engines = Vec::new();
    let mut ollama_loaded = Vec::new();

    if ollama_port_open {
        if let Ok(loaded) = fetch_ollama_loaded() {
            let active = !loaded.is_empty();
            let detail = if active {
                loaded
                    .iter()
                    .map(|m| format!("{} ({})", m.name, fmt_bytes_short(m.size)))
                    .collect::<Vec<_>>()
                    .join(", ")
            } else {
                if cfg.lang.eq_ignore_ascii_case("en") {
                    "Running · Idle".into()
                } else {
                    "Çalışıyor · Boşta".into()
                }
            };
            ollama_loaded = loaded;
            engines.push(ActiveEngine {
                name: "Ollama".into(),
                detail,
                active_workload: active,
            });
        }
    }
    if let Some(lm_models) = if lm_port_open {
        fetch_lm_studio_models()
    } else {
        None
    } {
        let active = !lm_models.is_empty();
        engines.push(ActiveEngine {
            name: "LM Studio".into(),
            detail: if active {
                lm_models.into_iter().take(2).collect::<Vec<_>>().join(", ")
            } else {
                if cfg.lang.eq_ignore_ascii_case("en") {
                    "Port 1234 open".into()
                } else {
                    "Port 1234 açık".into()
                }
            },
            active_workload: active,
        });
    } else if lm_studio_proc {
        engines.push(ActiveEngine {
            name: "LM Studio".into(),
            detail: if cfg.lang.eq_ignore_ascii_case("en") {
                "App running".into()
            } else {
                "Uygulama açık".into()
            },
            active_workload: false,
        });
    }
    if llama_cpp_mem > 0 || ports.iter().any(|p| p.port == 8080 && p.open) {
        engines.push(ActiveEngine {
            name: "llama.cpp".into(),
            detail: if llama_cpp_mem > 0 {
                fmt_bytes_short(llama_cpp_mem)
            } else {
                "Port 8080".into()
            },
            active_workload: true,
        });
    }
    if mlx_mem > 0 || ports.iter().any(|p| p.port == 8000 && p.open) {
        engines.push(ActiveEngine {
            name: "Apple MLX".into(),
            detail: if mlx_mem > 0 {
                fmt_bytes_short(mlx_mem)
            } else {
                "Port 8000".into()
            },
            active_workload: true,
        });
    }
    if jan_mem > 0 {
        engines.push(ActiveEngine {
            name: "Jan".into(),
            detail: fmt_bytes_short(jan_mem),
            active_workload: jan_mem > 512 * 1024 * 1024,
        });
    }
    if comfy_mem > 0 || ports.iter().any(|p| p.port == 8188 && p.open) {
        engines.push(ActiveEngine {
            name: "ComfyUI".into(),
            detail: if comfy_mem > 0 {
                fmt_bytes_short(comfy_mem)
            } else {
                "Port 8188".into()
            },
            active_workload: true,
        });
    }

    let legacy_fan_helper = audit_legacy_fan_helper();

    SystemSnapshot {
        chip_name,
        gpu_model,
        gpu_utilization_pct: gpu_telemetry.utilization_pct,
        gpu_unified_mem_bytes: gpu_telemetry.unified_mem_bytes,
        gpu_updated_at_epoch: gpu_telemetry.updated_at_epoch,
        gpu_budget_metric,
        gpu_utilization_metric,
        gpu_unified_mem_metric,
        model_id,
        os_version,
        memory_metric,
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
        gpu_limit_gb,
        cpu_temp_c,
        gpu_temp_c,
        ssd_temp_c,
        cpu_temp_metric,
        gpu_temp_metric,
        ssd_temp_metric,
        primary_fan_rpm_metric,
        thermal_capabilities,
        sensors,
        fans,
        fan_helper_ready: false,
        fan_helper_installed: legacy_fan_helper.present,
        fan_helper_outdated: legacy_fan_helper.present,
        legacy_fan_helper,
        fan_safety_override: safety_override,
        fan_thermal_state: thermal_state,
        fan_ai_boost_active: ai_boost_active,
        engines,
        ollama_loaded,
        installed_models: if ollama_port_open {
            fetch_installed_models_cached(force_refresh)
        } else {
            Vec::new()
        },
        top_procs,
        cleanable_apps,
        ports,
        launch_at_login: is_launch_at_login_cached(force_refresh),
    }
}

pub(crate) fn format_tray_title(
    cfg: &AppConfig,
    ram_pct: Option<f64>,
    temp_c: Option<f64>,
    fan_rpm: Option<u32>,
    active_ai: usize,
) -> String {
    let alert = ram_pct.is_some_and(|p| p >= 88.0) || temp_c.is_some_and(|t| t >= 85.0);
    let mut parts = Vec::new();
    if cfg.bar_show_ram {
        if let Some(pct) = ram_pct {
            parts.push(format!("{:.0}%", pct));
        }
    }
    if cfg.bar_show_temp {
        if let Some(c) = temp_c {
            let (val, unit) = if cfg.use_fahrenheit {
                (c * 9.0 / 5.0 + 32.0, "°F")
            } else {
                (c, "°C")
            };
            parts.push(if cfg.precise_temp {
                format!("{:.1}{}", val, unit)
            } else {
                format!("{:.0}{}", val, unit)
            });
        }
    }
    if cfg.bar_show_fan {
        if let Some(rpm) = fan_rpm {
            parts.push(format!("{}rpm", rpm));
        }
    }
    if cfg.bar_show_ai && active_ai > 0 {
        parts.push(format!("{} AI", active_ai));
    }
    if parts.is_empty() {
        if alert {
            "!".into()
        } else {
            String::new()
        }
    } else if alert {
        format!("! {}", parts.join(" · "))
    } else {
        parts.join(" · ")
    }
}

pub(crate) fn read_launchctl_env(key: &str) -> String {
    Command::new("/bin/launchctl")
        .args(["getenv", key])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

pub(crate) fn verified_closed_apps(
    attempted: &[String],
    still_running: &std::collections::HashSet<String>,
) -> Vec<String> {
    attempted
        .iter()
        .filter(|app| !still_running.contains(app.as_str()))
        .cloned()
        .collect()
}

fn running_closable_apps(sys: &mut System) -> std::collections::HashSet<String> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, UpdateKind};
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_memory()
            .with_exe(UpdateKind::OnlyIfNotSet),
    );
    let mut set = std::collections::HashSet::new();
    for proc_info in sys.processes().values() {
        let raw_name = proc_info.name().to_string_lossy();
        let grouped = resolve_process_app_name(&raw_name, proc_info.exe());
        if let Some(canonical) = canonical_closable_app(&grouped) {
            set.insert(canonical.to_string());
        }
    }
    set
}

pub(crate) fn clean_memory_impl(apps: Vec<String>, unload_models: bool) -> CleanResult {
    let mut sys = System::new().ok();
    // Use the single authoritative RAM function before & after cleanup
    let before_mem = exis_macos::read_system_memory().into_value();

    let running_before = sys.as_mut().map(running_closable_apps).unwrap_or_default();

    let unloaded_models = if unload_models {
        unload_ollama_impl()
    } else {
        0
    };
    let mut seen = std::collections::HashSet::new();
    let mut attempted = Vec::new();
    for app in apps {
        if let Some(canonical) = canonical_closable_app(&app) {
            if !seen.insert(canonical) {
                continue;
            }
            if !running_before.is_empty() && !running_before.contains(canonical) {
                continue;
            }
            if quit_gui_app(canonical) {
                attempted.push(canonical.to_string());
            }
        }
    }

    let closed = if !attempted.is_empty() {
        if let Some(s) = sys.as_mut() {
            let mut still_running = running_closable_apps(s);
            for _ in 0..10 {
                if attempted
                    .iter()
                    .all(|a| !still_running.contains(a.as_str()))
                {
                    break;
                }
                thread::sleep(Duration::from_millis(250));
                still_running = running_closable_apps(s);
            }
            verified_closed_apps(&attempted, &still_running)
        } else {
            Vec::new()
        }
    } else {
        if unloaded_models > 0 {
            thread::sleep(Duration::from_millis(1200));
        }
        Vec::new()
    };

    let after_mem = exis_macos::read_system_memory().into_value();
    let reclaimed_bytes = match (before_mem.as_ref(), after_mem.as_ref()) {
        (Some(before), Some(after)) => exis_core::compute_reclaimed_bytes(before, after),
        _ => 0,
    };

    CleanResult {
        closed_apps: closed,
        unloaded_models,
        reclaimed_bytes,
    }
}
