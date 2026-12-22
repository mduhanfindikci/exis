#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod gpu;
mod config;
use config::{AppConfig, sanitize_config};
#[cfg(test)]
use config::FanPreset;
mod mac_hw;
use gpu::{read_apple_gpu_telemetry};
#[cfg(test)]
use gpu::{parse_ioreg_gpu_output};

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};
use sysinfo::{Disks, System};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, State, WindowEvent};

const HELPER_INSTALL_PATH: &str = "/Library/Application Support/EXIS/exis-fan-helper";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ThermalPhase {
    Normal,
    Ramping,
    HoldingFloor,
    Emergency,
    SensorFault,
    HelperError,
}

impl ThermalPhase {
    fn as_str(self) -> &'static str {
        match self {
            ThermalPhase::Normal => "normal",
            ThermalPhase::Ramping => "ramping",
            ThermalPhase::HoldingFloor => "holding",
            ThermalPhase::Emergency => "emergency",
            ThermalPhase::SensorFault => "sensor_fault",
            ThermalPhase::HelperError => "helper_error",
        }
    }
}

#[derive(Clone, Debug)]
struct ThermalGuardState {
    phase: ThermalPhase,
    current_rpm: u32,
}

impl Default for ThermalGuardState {
    fn default() -> Self {
        Self {
            phase: ThermalPhase::Normal,
            current_rpm: 0,
        }
    }
}

struct AppState {
    config: Mutex<AppConfig>,
    safety_override: Mutex<bool>,
    ai_boost_active: Mutex<bool>,
    thermal_guard: Mutex<ThermalGuardState>,
}

// ==================== DATA MODELS ====================

#[derive(Deserialize, Default)]
struct OllamaPsResponse {
    #[serde(default)]
    models: Vec<OllamaModel>,
}

#[derive(Deserialize, Serialize, Default, Debug, Clone)]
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

#[derive(Deserialize, Serialize, Default, Debug, Clone)]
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

#[derive(Deserialize, Default)]
struct OpenAiModel {
    #[serde(default)]
    id: String,
}

#[derive(Serialize, Clone)]
struct TempSensor {
    name: String,
    category: String,
    icon: String, // "wifi" | "cpu" | "gpu" | "mem" | "power" | "ssd"
    temp_c: f64,
}

#[derive(Serialize, Clone)]
struct FanInfo {
    name: String,
    current_rpm: u32,
    min_rpm: u32,
    max_rpm: u32,
}

#[derive(Serialize, Clone)]
struct ActiveEngine {
    name: String,
    detail: String,
    active_workload: bool,
}

#[derive(Serialize, Clone)]
struct PortStatus {
    name: String,
    port: u16,
    open: bool,
    latency_ms: Option<u64>,
}

#[derive(Serialize, Clone)]
struct ProcessEntry {
    name: String,
    mem_bytes: u64,
    can_close: bool,
}

#[derive(Serialize, Clone)]
struct CleanResult {
    closed_apps: Vec<String>,
    unloaded_models: usize,
    reclaimed_bytes: u64,
}

#[derive(Serialize, Clone)]
struct SystemSnapshot {
    chip_name: String,
    gpu_model: String,
    gpu_utilization_pct: Option<f32>,
    gpu_unified_mem_bytes: Option<u64>,
    gpu_updated_at_epoch: Option<u64>,
    model_id: String,
    os_version: String,
    total_mem: u64,
    used_mem: u64,
    avail_mem: u64,
    used_swap: u64,
    total_swap: u64,
    ram_pct: f64,
    cpu_pct: f32,
    ssd_avail: u64,
    ssd_total: u64,
    mem_pressure: String,
    gpu_limit_gb: f64,
    cpu_temp_c: Option<f64>,
    gpu_temp_c: Option<f64>,
    ssd_temp_c: Option<f64>,
    sensors: Vec<TempSensor>,
    fans: Vec<FanInfo>,
    fan_helper_ready: bool,
    fan_safety_override: bool,
    fan_thermal_state: String,
    fan_ai_boost_active: bool,
    engines: Vec<ActiveEngine>,
    ollama_loaded: Vec<OllamaModel>,
    installed_models: Vec<InstalledModel>,
    top_procs: Vec<ProcessEntry>,
    cleanable_apps: Vec<ProcessEntry>,
    ports: Vec<PortStatus>,
    launch_at_login: bool,
}

#[derive(Serialize, Deserialize, Clone)]
struct OllamaTuning {
    flash_attention: bool,
    kv_cache_type: String,
    keep_alive: String,
    max_loaded_models: String,
    num_parallel: String,
}

// ==================== FAN HELPER EXECUTION ====================

static FAN_WATCHDOG: std::sync::OnceLock<Mutex<Option<std::process::Child>>> =
    std::sync::OnceLock::new();

fn watchdog_slot() -> &'static Mutex<Option<std::process::Child>> {
    FAN_WATCHDOG.get_or_init(|| Mutex::new(None))
}

fn is_fan_helper_ready() -> bool {
    let p = Path::new(HELPER_INSTALL_PATH);
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let parent_ok = p
            .parent()
            .and_then(|d| fs::symlink_metadata(d).ok())
            .map(|m| m.file_type().is_dir() && !m.file_type().is_symlink() && m.uid() == 0 && (m.mode() & 0o022) == 0)
            .unwrap_or(false);
        if !parent_ok {
            return false;
        }
        if let Ok(meta) = fs::symlink_metadata(p) {
            return meta.file_type().is_file()
                && !meta.file_type().is_symlink()
                && meta.uid() == 0
                && (meta.mode() & 0o4000) != 0
                && (meta.mode() & 0o022) == 0;
        }
    }
    false
}

const WATCHDOG_HEARTBEAT_TIMEOUT_MS: u64 = 10_000;

fn ensure_fan_watchdog() {
    if !is_fan_helper_ready() {
        return;
    }
    if let Ok(mut guard) = watchdog_slot().lock() {
        if let Some(child) = guard.as_mut() {
            if matches!(child.try_wait(), Ok(None)) {
                return;
            }
        }
        *guard = None;
        let ppid = std::process::id().to_string();
        let timeout_ms = WATCHDOG_HEARTBEAT_TIMEOUT_MS.to_string();
        if let Ok(child) = Command::new(HELPER_INSTALL_PATH)
            .env_clear()
            .args(["watch", &ppid, &timeout_ms])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
        {
            *guard = Some(child);
        }
    }
}

fn send_fan_watchdog_heartbeat() {
    use std::io::Write as _;
    if let Ok(mut guard) = watchdog_slot().lock() {
        let mut drop_dead = false;
        if let Some(child) = guard.as_mut() {
            let write_failed = child
                .stdin
                .as_mut()
                .is_some_and(|stdin| stdin.write_all(b"HB\n").and_then(|_| stdin.flush()).is_err());
            if !matches!(child.try_wait(), Ok(None)) || write_failed {
                drop_dead = true;
            }
        }
        if drop_dead {
            *guard = None;
        }
    }
}

fn stop_fan_watchdog() {
    if let Ok(mut guard) = watchdog_slot().lock() {
        if let Some(mut child) = guard.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn run_fan_helper(args: &[&str]) -> bool {
    if !is_fan_helper_ready() {
        return false;
    }
    if matches!(args.first().copied(), Some("set")) {
        ensure_fan_watchdog();
    }
    Command::new(HELPER_INSTALL_PATH)
        .env_clear()
        .args(args)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

const MIN_VALID_TEMP_C: f64 = 1.0;
const MAX_VALID_TEMP_C: f64 = 130.0;

fn is_valid_temp_c(t: f64) -> bool {
    t.is_finite() && (MIN_VALID_TEMP_C..=MAX_VALID_TEMP_C).contains(&t)
}

fn parse_mem_pressure(raw: &str) -> &'static str {
    match raw.trim() {
        "4" => "Kritik",
        "2" => "Uyarı",
        "1" => "Normal",
        _ => "Bilinmiyor",
    }
}

fn apply_fan_auto_all() -> bool {
    if !is_fan_helper_ready() {
        stop_fan_watchdog();
        return false;
    }
    let ok = if run_fan_helper(&["auto-all"]) {
        true
    } else {
        let count = mac_hw::read_fans().len();
        let mut per_fan_ok = count > 0;
        for i in 0..count {
            let idx_str = i.to_string();
            if !run_fan_helper(&["auto", &idx_str]) {
                per_fan_ok = false;
            }
        }
        per_fan_ok
    };
    if ok {
        stop_fan_watchdog();
    }
    ok
}

fn thermal_guard_thresholds(mode: &str) -> (f64, f64, f64) {
    match mode {
        "balanced" => (90.0, 82.0, 68.0),
        "late" => (98.0, 88.0, 72.0),
        _ => (95.0, 86.0, 70.0), // "soft" default
    }
}

fn compute_chip_avg_temp(sensors: &[TempSensor]) -> Option<f64> {
    let cpu_avg = sensors
        .iter()
        .find(|s| s.name == "CPU Core Average")
        .map(|s| s.temp_c)
        .filter(|&t| is_valid_temp_c(t));
    let gpu_avg = sensors
        .iter()
        .find(|s| s.name == "GPU Cluster Average")
        .map(|s| s.temp_c)
        .filter(|&t| is_valid_temp_c(t));
    match (cpu_avg, gpu_avg) {
        (Some(c), Some(g)) => Some(c.max(g)),
        (Some(c), None) => Some(c),
        (None, Some(g)) => Some(g),
        (None, None) => {
            let vals: Vec<f64> = sensors
                .iter()
                .filter(|s| (s.category == "CPU" || s.category == "GPU") && is_valid_temp_c(s.temp_c))
                .map(|s| s.temp_c)
                .collect();
            if vals.is_empty() {
                None
            } else {
                Some(vals.iter().sum::<f64>() / vals.len() as f64)
            }
        }
    }
}

fn per_fan_guard_rpm(
    phase: ThermalPhase,
    primary_floor: u32,
    primary_min: u32,
    primary_max: u32,
    fan: &FanInfo,
) -> u32 {
    let f_min = fan.min_rpm.max(800);
    let f_max = fan.max_rpm.max(f_min);
    if phase == ThermalPhase::Emergency {
        return f_max;
    }
    let p_min = primary_min.max(800);
    let p_max = primary_max.max(p_min);
    if p_max == p_min {
        return primary_floor.clamp(f_min, f_max);
    }
    let ratio = ((primary_floor.saturating_sub(p_min)) as f64 / (p_max - p_min) as f64).clamp(0.0, 1.0);
    let scaled = (f_min as f64 + ratio * (f_max - f_min) as f64).round() as u32;
    scaled.clamp(f_min, f_max)
}

fn evaluate_thermal_guard(
    state: &mut ThermalGuardState,
    enabled: bool,
    mode: &str,
    chip_temp: f64,
    observed_rpm: u32,
    min_rpm: u32,
    max_rpm: u32,
) -> Option<u32> {
    const HARD_EMERGENCY_TEMP: f64 = 100.0;
    const HARD_EMERGENCY_RELEASE: f64 = 95.0;
    const RAMP_STEP_RPM: u32 = 300;
    const EQUILIBRIUM_FLOOR_RPM: u32 = 2000;

    let safe_min = min_rpm.max(800);
    let safe_max = max_rpm.max(safe_min);
    let floor_rpm = EQUILIBRIUM_FLOOR_RPM.clamp(safe_min, safe_max);
    let (trigger_temp, cool_target, release_temp) = thermal_guard_thresholds(mode);

    // Fail-closed: missing, NaN, zero or out-of-range temperature forces macOS Automatic
    if !is_valid_temp_c(chip_temp) {
        state.phase = ThermalPhase::SensorFault;
        state.current_rpm = 0;
        return None;
    }

    // Recover cleanly once valid telemetry returns
    if matches!(state.phase, ThermalPhase::SensorFault | ThermalPhase::HelperError) {
        state.phase = ThermalPhase::Normal;
        state.current_rpm = 0;
    }

    // Mandatory hardware safety lock at 100C regardless of soft-guard toggle
    if chip_temp >= HARD_EMERGENCY_TEMP {
        state.phase = ThermalPhase::Emergency;
        state.current_rpm = safe_max;
        return Some(safe_max);
    }

    if !enabled {
        if state.phase == ThermalPhase::Emergency && chip_temp >= HARD_EMERGENCY_RELEASE {
            state.current_rpm = safe_max;
            return Some(safe_max);
        }
        state.phase = ThermalPhase::Normal;
        state.current_rpm = 0;
        return None;
    }

    match state.phase {
        ThermalPhase::Emergency => {
            if chip_temp >= HARD_EMERGENCY_RELEASE {
                state.current_rpm = safe_max;
                Some(safe_max)
            } else if chip_temp <= cool_target {
                state.phase = ThermalPhase::HoldingFloor;
                state.current_rpm = floor_rpm;
                Some(floor_rpm)
            } else {
                state.phase = ThermalPhase::Ramping;
                state.current_rpm = state
                    .current_rpm
                    .saturating_sub(RAMP_STEP_RPM)
                    .clamp(floor_rpm, safe_max);
                Some(state.current_rpm)
            }
        }
        ThermalPhase::Normal | ThermalPhase::SensorFault | ThermalPhase::HelperError => {
            if chip_temp >= trigger_temp {
                state.phase = ThermalPhase::Ramping;
                let start = observed_rpm
                    .max(safe_min)
                    .saturating_add(RAMP_STEP_RPM)
                    .max(floor_rpm)
                    .min(safe_max);
                state.current_rpm = start;
                Some(start)
            } else {
                state.current_rpm = 0;
                None
            }
        }
        ThermalPhase::Ramping => {
            if chip_temp <= cool_target {
                state.phase = ThermalPhase::HoldingFloor;
                state.current_rpm = floor_rpm;
                Some(floor_rpm)
            } else if chip_temp >= trigger_temp - 2.0 {
                let next = state
                    .current_rpm
                    .max(observed_rpm)
                    .max(floor_rpm)
                    .saturating_add(RAMP_STEP_RPM)
                    .min(safe_max);
                state.current_rpm = next;
                Some(next)
            } else {
                let hold = state.current_rpm.clamp(floor_rpm, safe_max);
                state.current_rpm = hold;
                Some(hold)
            }
        }
        ThermalPhase::HoldingFloor => {
            if chip_temp >= trigger_temp {
                state.phase = ThermalPhase::Ramping;
                let next = floor_rpm.saturating_add(RAMP_STEP_RPM).min(safe_max);
                state.current_rpm = next;
                Some(next)
            } else if chip_temp <= release_temp {
                state.phase = ThermalPhase::Normal;
                state.current_rpm = 0;
                None
            } else {
                state.current_rpm = floor_rpm;
                Some(floor_rpm)
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum FanAction {
    AutoAll,
    SetFans(Vec<(usize, u32)>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FanTickPlan {
    action: FanAction,
    safety_active: bool,
    ai_boost: bool,
}

fn plan_fan_tick(
    cfg: &AppConfig,
    sensors: &[TempSensor],
    fans: &[FanInfo],
    has_active_ai: bool,
    high_stress: bool,
    guard_state: &mut ThermalGuardState,
) -> FanTickPlan {
    let primary_fan = &fans[0];
    let chip_temp_opt = compute_chip_avg_temp(sensors);
    let guard_floor = evaluate_thermal_guard(
        guard_state,
        cfg.thermal_guard_enabled,
        &cfg.thermal_guard_mode,
        chip_temp_opt.unwrap_or(f64::NAN),
        primary_fan.current_rpm,
        primary_fan.min_rpm,
        primary_fan.max_rpm,
    );

    // Fail-safe: without valid CPU/GPU temperature telemetry, never hold manual RPM
    let Some(chip_temp) = chip_temp_opt else {
        return FanTickPlan {
            action: FanAction::AutoAll,
            safety_active: true,
            ai_boost: false,
        };
    };

    let safety_active = guard_state.phase != ThermalPhase::Normal;
    let guard_phase = guard_state.phase;

    let guard_targets = |floor: u32| -> Vec<(usize, u32)> {
        fans.iter()
            .enumerate()
            .map(|(i, f)| {
                let rpm = per_fan_guard_rpm(
                    guard_phase,
                    floor,
                    primary_fan.min_rpm,
                    primary_fan.max_rpm,
                    f,
                );
                (i, rpm)
            })
            .collect()
    };

    // Single-select Auto-Switch Rule
    let ai_boost = match cfg.auto_switch_mode.as_str() {
        "ai" => has_active_ai,
        "stress" => high_stress || chip_temp >= 75.0,
        _ => false,
    };
    let target_id = if ai_boost {
        &cfg.ai_cool_preset_id
    } else {
        &cfg.active_preset_id
    };

    let preset = cfg
        .presets
        .iter()
        .find(|p| &p.id == target_id)
        .or_else(|| cfg.presets.first());

    let Some(p) = preset else {
        let action = match guard_floor {
            Some(floor) => FanAction::SetFans(guard_targets(floor)),
            None => FanAction::AutoAll,
        };
        return FanTickPlan {
            action,
            safety_active,
            ai_boost,
        };
    };

    let action = match p.mode.as_str() {
        "fixed" => {
            let targets = fans
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    let f_min = f.min_rpm.max(800);
                    let f_max = f.max_rpm.max(f_min);
                    let mut rpm = p.fixed_rpm.clamp(f_min, f_max);
                    if let Some(floor) = guard_floor {
                        let g_rpm = per_fan_guard_rpm(
                            guard_phase,
                            floor,
                            primary_fan.min_rpm,
                            primary_fan.max_rpm,
                            f,
                        );
                        rpm = rpm.max(g_rpm);
                    }
                    (i, rpm)
                })
                .collect();
            FanAction::SetFans(targets)
        }
        "sensor" => {
            // If configured sensor exists with an invalid reading, fail closed to macOS Auto
            let configured = sensors.iter().find(|s| s.name == p.sensor_name);
            let target_temp = match configured {
                Some(s) if is_valid_temp_c(s.temp_c) => Some(s.temp_c),
                Some(_) => None,
                None => sensors
                    .iter()
                    .find(|s| s.name == "CPU Core Average" && is_valid_temp_c(s.temp_c))
                    .map(|s| s.temp_c),
            };

            let Some(temp) = target_temp else {
                guard_state.phase = ThermalPhase::SensorFault;
                guard_state.current_rpm = 0;
                return FanTickPlan {
                    action: FanAction::AutoAll,
                    safety_active: true,
                    ai_boost: false,
                };
            };

            let span = (p.max_temp - p.start_temp).max(5.0);
            let ratio = ((temp - p.start_temp) / span).clamp(0.0, 1.0);

            let targets = fans
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    let f_min = f.min_rpm.max(800);
                    let f_max = f.max_rpm.max(f_min.max(1200));
                    let mut target =
                        (f_min as f64 + ratio * (f_max - f_min) as f64).round() as u32;
                    if let Some(floor) = guard_floor {
                        let g_rpm = per_fan_guard_rpm(
                            guard_phase,
                            floor,
                            primary_fan.min_rpm,
                            primary_fan.max_rpm,
                            f,
                        );
                        target = target.max(g_rpm);
                    }
                    (i, target.clamp(f_min, f_max))
                })
                .collect();
            FanAction::SetFans(targets)
        }
        _ => match guard_floor {
            Some(floor) => FanAction::SetFans(guard_targets(floor)),
            None => FanAction::AutoAll,
        },
    };

    FanTickPlan {
        action,
        safety_active,
        ai_boost,
    }
}

fn apply_fan_preset_tick(
    cfg: &AppConfig,
    sensors: &[TempSensor],
    fans: &[FanInfo],
    has_active_ai: bool,
    high_stress: bool,
    guard_state: &mut ThermalGuardState,
) -> (bool, bool) {
    if fans.is_empty() || !is_fan_helper_ready() {
        guard_state.phase = ThermalPhase::Normal;
        guard_state.current_rpm = 0;
        return (false, false);
    }

    let plan = plan_fan_tick(cfg, sensors, fans, has_active_ai, high_stress, guard_state);
    match plan.action {
        FanAction::AutoAll => {
            if !apply_fan_auto_all() {
                guard_state.phase = ThermalPhase::HelperError;
                guard_state.current_rpm = 0;
                return (true, false);
            }
        }
        FanAction::SetFans(targets) => {
            let mut all_ok = true;
            for (i, rpm) in targets {
                if !run_fan_helper(&["set", &i.to_string(), &rpm.to_string()]) {
                    all_ok = false;
                }
            }
            if !all_ok {
                let _ = apply_fan_auto_all();
                guard_state.phase = ThermalPhase::HelperError;
                guard_state.current_rpm = 0;
                return (true, false);
            }
        }
    }

    (plan.safety_active, plan.ai_boost)
}

// ==================== SYSTEM TELEMETRY & APP CLEANER ====================

fn read_sysctl(key: &str) -> String {
    Command::new("sysctl")
        .args(["-n", key])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn read_os_version() -> String {
    let ver = Command::new("sw_vers")
        .args(["-productVersion"])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|| "macOS".into());
    format!("macOS {}", ver)
}

fn is_valid_ai_health_body(port: u16, body: &str) -> bool {
    let lower = body.to_ascii_lowercase();
    match port {
        8080 => {
            lower.contains("\"status\"")
                || lower.contains("\"data\"")
                || lower.contains("\"models\"")
                || lower.contains("\"slots\"")
        }
        8000 => {
            lower.contains("\"data\"")
                || lower.contains("\"object\"")
                || lower.contains("\"models\"")
        }
        8188 => {
            lower.contains("\"system\"")
                || lower.contains("\"devices\"")
                || lower.contains("comfyui")
        }
        _ => true,
    }
}

fn verify_ai_service_http(port: u16) -> bool {
    let paths: &[&str] = match port {
        8080 => &["/health", "/v1/models"],
        8000 => &["/v1/models"],
        8188 => &["/system_stats"],
        _ => return true,
    };
    let agent = local_http_agent(Duration::from_millis(180));
    for path in paths {
        let url = format!("http://127.0.0.1:{port}{path}");
        if let Ok(resp) = agent.get(&url).call() {
            if let Ok(body) = resp.into_body().read_to_string() {
                if is_valid_ai_health_body(port, &body) {
                    return true;
                }
            }
        }
    }
    false
}

fn probe_port(name: &str, port: u16) -> PortStatus {
    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
    let start = Instant::now();
    let tcp_open = TcpStream::connect_timeout(&addr, Duration::from_millis(100)).is_ok();
    let open = tcp_open && verify_ai_service_http(port);
    PortStatus {
        name: name.into(),
        port,
        open,
        latency_ms: if open { Some(start.elapsed().as_millis() as u64) } else { None },
    }
}

fn local_http_agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .build()
        .new_agent()
}

fn fetch_ollama_loaded() -> Result<Vec<OllamaModel>, ()> {
    let resp = local_http_agent(Duration::from_millis(220)).get("http://127.0.0.1:11434/api/ps").call()
        .map_err(|_| ())?;
    let body = resp.into_body().read_to_string().map_err(|_| ())?;
    let parsed: OllamaPsResponse = serde_json::from_str(&body).map_err(|_| ())?;
    Ok(parsed.models)
}

fn fetch_installed_models() -> Vec<InstalledModel> {
    let Ok(resp) = local_http_agent(Duration::from_millis(220)).get("http://127.0.0.1:11434/api/tags").call()
    else {
        return Vec::new();
    };
    let mut models = resp
        .into_body().read_to_string()
        .ok()
        .and_then(|b| serde_json::from_str::<OllamaTagsResponse>(&b).ok())
        .map(|r| r.models)
        .unwrap_or_default();
    models.sort_by_key(|a| std::cmp::Reverse(a.size));
    models
}

fn fetch_lm_studio_models() -> Option<Vec<String>> {
    let resp = local_http_agent(Duration::from_millis(180)).get("http://127.0.0.1:1234/v1/models").call()
        .ok()?;
    let body = resp.into_body().read_to_string().ok()?;
    let parsed: OpenAiModelsResponse = serde_json::from_str(&body).ok()?;
    Some(parsed.data.into_iter().map(|m| m.id).collect())
}

fn is_system_process(raw: &str) -> bool {
    let l = raw.to_lowercase();
    if l.starts_with("com.apple.") {
        return true;
    }
    const SYS: &[&str] = &[
        "mtlcompilerservice", "applespell", "mdworker", "mds", "windowserver",
        "spotlight", "kernel_task", "launchd", "loginwindow", "coreaudiod",
        "bluetoothd", "cloudd", "nsurlsessiond", "cfprefsd", "trustd",
        "distnoted", "logd", "runningboardd", "coreservicesd", "iconservices",
        "bird", "photolibraryd", "mediaanalysisd", "assistantd", "siri",
        "controlcenter", "dock", "systemuiserver", "usernoted", "fileproviderd",
        "rapportd", "sharingd", "locationd", "apfsd", "fseventsd", "timed",
        "notifyd", "powerd", "thermald", "universalcontrol", "biomed",
        "wallpaper", "corespotlightd", "screencaptureui", "intelligenceplatformd",
        "triald", "contextstored", "routined", "suggestd", "knowledge-agent",
        "exis", "localai-guard", "gemini", "finder",
    ];
    SYS.iter().any(|p| l.starts_with(p))
}

fn group_app_name(raw: &str) -> String {
    if raw.starts_with("Google Chrome") { return "Google Chrome".into(); }
    if raw.starts_with("Code Helper") || raw.starts_with("Visual Studio Code") || raw == "Electron" { return "Visual Studio Code".into(); }
    // Never map com.apple.WebKit to Safari (prevents ghost Safari entries!)
    if raw == "Safari" || raw.starts_with("Safari ") { return "Safari".into(); }
    if raw.eq_ignore_ascii_case("ollama") || raw.starts_with("Ollama") { return "Ollama".into(); }
    if raw.starts_with("LM Studio") { return "LM Studio".into(); }
    if raw.starts_with("Cursor") { return "Cursor".into(); }
    if raw.starts_with("Slack") { return "Slack".into(); }
    if raw.starts_with("Discord") { return "Discord".into(); }
    if raw.starts_with("Spotify") { return "Spotify".into(); }
    if raw.starts_with("Brave Browser") { return "Brave Browser".into(); }
    if raw.starts_with("Firefox") || raw.starts_with("plugin-container") { return "Firefox".into(); }
    if raw.starts_with("Arc") && (raw == "Arc" || raw.starts_with("Arc Helper")) { return "Arc".into(); }
    if raw.starts_with("Telegram") { return "Telegram".into(); }
    if raw.starts_with("WhatsApp") { return "WhatsApp".into(); }
    if raw.starts_with("Notion") { return "Notion".into(); }
    if raw.starts_with("Figma") { return "Figma".into(); }
    if raw.contains(" Helper") {
        if let Some(base) = raw.split(" Helper").next() {
            let trimmed = base.trim();
            if !trimmed.is_empty() { return trimmed.into(); }
        }
    }
    raw.into()
}

fn canonical_closable_app(name: &str) -> Option<&'static str> {
    const CLOSABLE: &[&str] = &[
        "Google Chrome", "Safari", "Arc", "Brave Browser", "Firefox",
        "Slack", "Discord", "Spotify", "Telegram", "WhatsApp",
        "Visual Studio Code", "Cursor", "Notion", "Figma",
        "Microsoft Teams", "Zoom", "Mail", "Messages", "Music", "Photos", "Preview",
    ];
    CLOSABLE.iter().copied().find(|a| a.eq_ignore_ascii_case(name))
}

fn is_safely_closable_app(name: &str) -> bool {
    canonical_closable_app(name).is_some()
}

fn quit_gui_app(app_name: &str) {
    let safe = app_name.replace('"', "");
    let script = format!("tell application \"{}\" to quit", safe);
    let _ = Command::new("osascript").args(["-e", &script]).output();
}

fn fmt_bytes_short(bytes: u64) -> String {
    let gb = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    if gb >= 1.0 { format!("{:.1} GB", gb) } else { format!("{:.0} MB", bytes as f64 / (1024.0 * 1024.0)) }
}

fn launch_agent_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join("Library/LaunchAgents/com.mduhanfindikci.exis.plist")
}

fn is_service_disabled_in_launchctl(output: &str, label: &str) -> bool {
    let needle = format!("\"{label}\"");
    output.lines().any(|line| {
        if !line.contains(&needle) {
            return false;
        }
        let lower = line.to_ascii_lowercase();
        lower.contains("=> disabled") || lower.contains("=> true")
    })
}

fn is_launch_at_login() -> bool {
    if !launch_agent_path().exists() {
        return false;
    }
    let uid = Command::new("id")
        .arg("-u")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|| "501".into());
    let domain = format!("gui/{uid}");
    match Command::new("launchctl")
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

fn set_launch_at_login_impl(enable: bool) {
    let plist = launch_agent_path();
    let uid = Command::new("id").arg("-u").output().ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|| "501".into());
    let domain = format!("gui/{}", uid);
    let _ = Command::new("launchctl").args(["bootout", &domain, &plist.to_string_lossy()]).output();
    if !enable {
        let _ = fs::remove_file(&plist);
        return;
    }
    let app_bin = PathBuf::from("/Applications/EXIS.app/Contents/MacOS/exis");
    let exe_path = if app_bin.exists() { app_bin } else { std::env::current_exe().unwrap_or(app_bin) };
    if let Some(parent) = plist.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let content = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n    <key>Label</key>\n    <string>com.mduhanfindikci.exis</string>\n    <key>ProgramArguments</key>\n    <array>\n        <string>{}</string>\n    </array>\n    <key>RunAtLoad</key>\n    <true/>\n</dict>\n</plist>\n",
        exe_path.to_string_lossy()
    );
    let _ = fs::write(&plist, content);
}

fn unload_ollama_impl() -> usize {
    let Ok(models) = fetch_ollama_loaded() else { return 0; };
    let mut count = 0;
    for m in models {
        let payload = serde_json::json!({ "model": m.name, "keep_alive": 0 }).to_string();
        if local_http_agent(Duration::from_secs(3)).post("http://127.0.0.1:11434/api/generate").header("Content-Type", "application/json").send(payload.as_str())
            .is_ok()
        {
            count += 1;
        }
    }
    count
}

fn collect_snapshot(cfg: &AppConfig, safety_override: bool, ai_boost_active: bool, thermal_state: String) -> SystemSnapshot {
    static SNAPSHOT_SYS: std::sync::OnceLock<Mutex<System>> = std::sync::OnceLock::new();
    let sys_mutex = SNAPSHOT_SYS.get_or_init(|| {
        let mut s = System::new_all().expect("failed to initialize sysinfo::System");
        thread::sleep(Duration::from_millis(120));
        s.refresh_cpu_usage();
        Mutex::new(s)
    });
    let mut sys = sys_mutex.lock().unwrap_or_else(|e| e.into_inner());
    sys.refresh_all();
    let disks = Disks::new_with_refreshed_list().ok();

    let total_mem = sys.total_memory();
    let used_mem = sys.used_memory();
    let avail_mem = sys.available_memory();
    let used_swap = sys.used_swap();
    let total_swap = sys.total_swap();
    let cpu_pct = sys.global_cpu_usage();
    let ram_pct = if total_mem > 0 { (used_mem as f64 / total_mem as f64) * 100.0 } else { 0.0 };

    let gpu_telemetry = read_apple_gpu_telemetry();
    let chip_name = sys.cpus().first().map(|c| c.brand().trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "Apple Silicon".into());
    let model_id = read_sysctl("hw.model");
    let os_version = read_os_version();

    let (mut ssd_avail, mut ssd_total) = (0u64, 0u64);
    for d in disks.iter().flat_map(|ds| ds.iter()) {
        if d.mount_point() == Path::new("/") {
            ssd_avail = d.available_space();
            ssd_total = d.total_space();
            break;
        }
    }

    let pressure_raw = read_sysctl("kern.memorystatus_vm_pressure_level");
    let mem_pressure = parse_mem_pressure(&pressure_raw).to_string();

    let wired_mb = read_sysctl("iogpu.wired_limit_mb").parse::<u64>().unwrap_or(0);
    let gpu_limit_gb = if wired_mb > 0 { wired_mb as f64 / 1024.0 } else { (total_mem as f64 / (1024.0 * 1024.0 * 1024.0)) * 0.75 };

    let sensors = mac_hw::read_temp_sensors();
    let fans = mac_hw::read_fans();

    let cpu_temp_c = sensors.iter().find(|s| s.name == "CPU Core Average").map(|s| s.temp_c)
        .or_else(|| sensors.iter().find(|s| s.category == "CPU").map(|s| s.temp_c));
    let gpu_temp_c = sensors.iter().find(|s| s.name == "GPU Cluster Average").map(|s| s.temp_c)
        .or_else(|| sensors.iter().find(|s| s.category == "GPU").map(|s| s.temp_c));
    let ssd_temp_c = sensors.iter().find(|s| s.category == "Disk Sürücüleri").map(|s| s.temp_c);

    // Track exact running GUI apps to guarantee no ghost buttons
    let mut proc_totals: HashMap<String, u64> = HashMap::new();
    let mut cleanable_totals: HashMap<String, u64> = HashMap::new();
    let mut lm_studio_proc = false;
    let mut llama_cpp_mem = 0u64;
    let mut mlx_mem = 0u64;
    let mut jan_mem = 0u64;
    let mut comfy_mem = 0u64;

    for proc_info in sys.processes().values() {
        let raw_name = proc_info.name().to_string_lossy().into_owned();
        let lower = raw_name.to_lowercase();
        let mem = proc_info.memory();

        if lower.contains("lm studio") || lower == "lms" { lm_studio_proc = true; }
        if lower.contains("llama-server") || lower.contains("llama-cli") || lower.contains("llama.cpp") { llama_cpp_mem += mem; }
        if lower == "jan" || lower.contains("cortex") { jan_mem += mem; }
        let cmd_str = proc_info.cmd().iter().map(|a| a.to_string_lossy()).collect::<Vec<_>>().join(" ").to_lowercase();
        if cmd_str.contains("mlx_lm") || cmd_str.contains("mlx.server") { mlx_mem += mem; }
        if cmd_str.contains("comfyui") { comfy_mem += mem; }

        if cfg.hide_system_procs && is_system_process(&raw_name) {
            continue;
        }
        let grouped = group_app_name(&raw_name);
        *proc_totals.entry(grouped.clone()).or_insert(0) += mem;
        if is_safely_closable_app(&grouped) {
            *cleanable_totals.entry(grouped).or_insert(0) += mem;
        }
    }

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
        .map(|(name, mem_bytes)| ProcessEntry { name, mem_bytes, can_close: true })
        .collect();

    let ports = vec![
        probe_port("Ollama", 11434),
        probe_port("LM Studio", 1234),
        probe_port("llama.cpp", 8080),
        probe_port("Apple MLX", 8000),
        probe_port("ComfyUI", 8188),
        probe_port("Open WebUI", 3000),
    ];

    let mut engines = Vec::new();
    let mut ollama_loaded = Vec::new();

    if let Ok(loaded) = fetch_ollama_loaded() {
        let active = !loaded.is_empty();
        let detail = if active {
            loaded.iter().map(|m| format!("{} ({})", m.name, fmt_bytes_short(m.size))).collect::<Vec<_>>().join(", ")
        } else {
            if cfg.lang.eq_ignore_ascii_case("en") { "Active · Idle".into() } else { "Aktif · Beklemede".into() }
        };
        ollama_loaded = loaded;
        engines.push(ActiveEngine { name: "Ollama".into(), detail, active_workload: active });
    }
    if let Some(lm_models) = fetch_lm_studio_models() {
        let active = !lm_models.is_empty();
        engines.push(ActiveEngine {
            name: "LM Studio".into(),
            detail: if active { lm_models.into_iter().take(2).collect::<Vec<_>>().join(", ") } else { if cfg.lang.eq_ignore_ascii_case("en") { "Port 1234 open".into() } else { "Port 1234 açık".into() } },
            active_workload: active,
        });
    } else if lm_studio_proc {
        engines.push(ActiveEngine { name: "LM Studio".into(), detail: if cfg.lang.eq_ignore_ascii_case("en") { "App running".into() } else { "Uygulama açık".into() }, active_workload: false });
    }
    if llama_cpp_mem > 0 || ports.iter().any(|p| p.port == 8080 && p.open) {
        engines.push(ActiveEngine { name: "llama.cpp".into(), detail: if llama_cpp_mem > 0 { fmt_bytes_short(llama_cpp_mem) } else { "Port 8080".into() }, active_workload: true });
    }
    if mlx_mem > 0 || ports.iter().any(|p| p.port == 8000 && p.open) {
        engines.push(ActiveEngine { name: "Apple MLX".into(), detail: if mlx_mem > 0 { fmt_bytes_short(mlx_mem) } else { "Port 8000".into() }, active_workload: true });
    }
    if jan_mem > 0 {
        engines.push(ActiveEngine { name: "Jan".into(), detail: fmt_bytes_short(jan_mem), active_workload: jan_mem > 512 * 1024 * 1024 });
    }
    if comfy_mem > 0 || ports.iter().any(|p| p.port == 8188 && p.open) {
        engines.push(ActiveEngine { name: "ComfyUI".into(), detail: if comfy_mem > 0 { fmt_bytes_short(comfy_mem) } else { "Port 8188".into() }, active_workload: true });
    }

    SystemSnapshot {
        chip_name,
        gpu_model: gpu_telemetry.model,
        gpu_utilization_pct: gpu_telemetry.utilization_pct,
        gpu_unified_mem_bytes: gpu_telemetry.unified_mem_bytes,
        gpu_updated_at_epoch: gpu_telemetry.updated_at_epoch,
        model_id,
        os_version,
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
        sensors,
        fans,
        fan_helper_ready: is_fan_helper_ready(),
        fan_safety_override: safety_override,
        fan_thermal_state: thermal_state,
        fan_ai_boost_active: ai_boost_active,
        engines,
        ollama_loaded,
        installed_models: fetch_installed_models(),
        top_procs,
        cleanable_apps,
        ports,
        launch_at_login: is_launch_at_login(),
    }
}

fn format_tray_title(cfg: &AppConfig, ram_pct: f64, temp_c: Option<f64>, fan_rpm: Option<u32>, active_ai: usize) -> String {
    let alert = ram_pct >= 88.0 || temp_c.unwrap_or(0.0) >= 85.0;
    let mut parts = Vec::new();
    if cfg.bar_show_ram { parts.push(format!("{:.0}%", ram_pct)); }
    if cfg.bar_show_temp {
        if let Some(c) = temp_c {
            let (val, unit) = if cfg.use_fahrenheit { (c * 9.0 / 5.0 + 32.0, "°F") } else { (c, "°C") };
            parts.push(if cfg.precise_temp { format!("{:.1}{}", val, unit) } else { format!("{:.0}{}", val, unit) });
        }
    }
    if cfg.bar_show_fan {
        if let Some(rpm) = fan_rpm { parts.push(format!("{}rpm", rpm)); }
    }
    if cfg.bar_show_ai && active_ai > 0 { parts.push(format!("{} AI", active_ai)); }
    if parts.is_empty() {
        if alert { "!".into() } else { String::new() }
    } else if alert {
        format!("! {}", parts.join(" · "))
    } else {
        parts.join(" · ")
    }
}

fn read_launchctl_env(key: &str) -> String {
    Command::new("launchctl").args(["getenv", key]).output().ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn clean_memory_impl(apps: Vec<String>, unload_models: bool) -> CleanResult {
    let mut sys = System::new().ok();
    let before_avail = sys
        .as_mut()
        .map(|s| {
            s.refresh_memory();
            s.available_memory()
        })
        .unwrap_or(0);

    let unloaded_models = if unload_models { unload_ollama_impl() } else { 0 };
    let mut closed = Vec::new();
    for app in apps {
        if let Some(canonical) = canonical_closable_app(&app) {
            quit_gui_app(canonical);
            closed.push(canonical.to_string());
        }
    }

    if !closed.is_empty() || unloaded_models > 0 {
        thread::sleep(Duration::from_millis(1600));
    }
    let after_avail = sys
        .as_mut()
        .map(|s| {
            s.refresh_memory();
            s.available_memory()
        })
        .unwrap_or(before_avail);
    let reclaimed_bytes = after_avail.saturating_sub(before_avail);

    CleanResult {
        closed_apps: closed,
        unloaded_models,
        reclaimed_bytes,
    }
}

// ==================== TAURI COMMANDS ====================

#[tauri::command]
fn get_snapshot(state: State<AppState>) -> SystemSnapshot {
    let cfg = state.config.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let safe = *state.safety_override.lock().unwrap_or_else(|e| e.into_inner());
    let boost = *state.ai_boost_active.lock().unwrap_or_else(|e| e.into_inner());
    let t_state = state
        .thermal_guard
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .phase
        .as_str()
        .to_string();
    collect_snapshot(&cfg, safe, boost, t_state)
}

#[tauri::command]
fn get_config(state: State<AppState>) -> AppConfig {
    state.config.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[tauri::command]
fn save_config(
    app: tauri::AppHandle,
    state: State<AppState>,
    mut new_cfg: AppConfig,
) -> Result<(), String> {
    sanitize_config(&mut new_cfg);
    new_cfg.save()?;
    #[cfg(target_os = "macos")]
    {
        let policy = if new_cfg.show_dock_icon {
            tauri::ActivationPolicy::Regular
        } else {
            tauri::ActivationPolicy::Accessory
        };
        let _ = app.set_activation_policy(policy);
    }
    *state.config.lock().unwrap_or_else(|e| e.into_inner()) = new_cfg.clone();
    let handle = app.clone();
    // Apply fan preset immediately on change
    thread::spawn(move || {
        let sensors = mac_hw::read_temp_sensors();
        let fans = mac_hw::read_fans();
        let has_ai = fetch_ollama_loaded().map(|m| !m.is_empty()).unwrap_or(false)
            || fetch_lm_studio_models().map(|m| !m.is_empty()).unwrap_or(false);
        let st = handle.state::<AppState>();
        let (safety, boost) = {
            let mut guard = st.thermal_guard.lock().unwrap_or_else(|e| e.into_inner());
            apply_fan_preset_tick(&new_cfg, &sensors, &fans, has_ai, false, &mut guard)
        };
        *st.safety_override.lock().unwrap_or_else(|e| e.into_inner()) = safety;
        *st.ai_boost_active.lock().unwrap_or_else(|e| e.into_inner()) = boost;
    });
    Ok(())
}

#[tauri::command]
fn install_fan_helper() -> Result<bool, String> {
    if mac_hw::read_fans().is_empty() {
        return Err("Bu Mac modelinde kontrol edilebilir donanım fanı bulunmuyor (pasif soğutma).".into());
    }

    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .and_then(|d| fs::canonicalize(d).ok())
        .ok_or_else(|| "Uygulama dizini doğrulanamadı.".to_string())?;

    let candidate = exe_dir.join("exis-fan-helper");
    let meta = fs::symlink_metadata(&candidate).map_err(|_| {
        "Paket içi exis-fan-helper dosyası bulunamadı. Önce 'cargo build --bin exis-fan-helper' çalıştırın."
            .to_string()
    })?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err("Güvenlik ihlali: exis-fan-helper geçerli bir normal dosya değil.".into());
    }

    let src = fs::canonicalize(&candidate)
        .map_err(|_| "exis-fan-helper dosya yolu doğrulanamadı.".to_string())?;
    if !src.starts_with(&exe_dir) {
        return Err("Güvenlik ihlali: yardımcı dosya uygulama paketi dışında.".into());
    }

    let src_raw = src
        .to_str()
        .ok_or_else(|| "Geçersiz UTF-8 dosya yolu.".to_string())?;
    if src_raw.chars().any(|c| c.is_control()) {
        return Err("Güvenlik ihlali: dosya yolunda geçersiz karakter algılandı.".into());
    }

    let src_sh = src_raw.replace('\'', "'\\''");
    let dst_dir = "/Library/Application Support/EXIS";
    let tmp_path = format!("{}/.exis-fan-helper.tmp.$$", dst_dir);
    let shell_cmd = format!(
        "mkdir -p '{d}' && chown root:wheel '{d}' && chmod 755 '{d}' && rm -f '{t}' && cp '{s}' '{t}' && chown root:wheel '{t}' && chmod 4755 '{t}' && mv -f '{t}' '{h}'",
        d = dst_dir,
        t = tmp_path,
        s = src_sh,
        h = HELPER_INSTALL_PATH
    );
    let apple_script = format!(
        "do shell script \"{}\" with administrator privileges",
        shell_cmd.replace('\\', "\\\\").replace('"', "\\\"")
    );

    let out = Command::new("osascript")
        .args(["-e", &apple_script])
        .output()
        .map_err(|e| e.to_string())?;

    if out.status.success() && is_fan_helper_ready() {
        Ok(true)
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() { "Yönetici izni iptal edildi.".into() } else { err })
    }
}

#[tauri::command]
fn uninstall_fan_helper() -> Result<bool, String> {
    if is_fan_helper_ready() && !apply_fan_auto_all() {
        return Err(
            "Tüm fanların macOS Otomatik moduna döndüğü doğrulanamadı. Güvenlik için watchdog ve exis-fan-helper korunuyor."
                .into(),
        );
    }
    stop_fan_watchdog();
    let shell_cmd = format!("rm -f '{}' && rmdir '/Library/Application Support/EXIS' 2>/dev/null || true", HELPER_INSTALL_PATH);
    let apple_script = format!(
        "do shell script \"{}\" with administrator privileges",
        shell_cmd.replace('"', "\\\"")
    );
    let out = Command::new("osascript").args(["-e", &apple_script]).output().map_err(|e| e.to_string())?;
    Ok(out.status.success())
}

#[tauri::command]
fn set_launch_at_login(enable: bool) -> bool {
    set_launch_at_login_impl(enable);
    is_launch_at_login()
}

#[tauri::command]
fn unload_ollama() -> usize {
    unload_ollama_impl()
}

#[tauri::command]
fn clean_memory(apps: Vec<String>, unload_models: bool) -> CleanResult {
    clean_memory_impl(apps, unload_models)
}

#[tauri::command]
fn quit_single_app(app_name: String) {
    if let Some(canonical) = canonical_closable_app(&app_name) {
        quit_gui_app(canonical);
        thread::sleep(Duration::from_millis(1200));
    }
}

fn current_uid() -> String {
    Command::new("id")
        .arg("-u")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "501".into())
}

fn find_ollama_launch_agent() -> Option<(String, PathBuf)> {
    let home = std::env::var("HOME").ok()?;
    let dir = PathBuf::from(home).join("Library/LaunchAgents");
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("plist") {
            continue;
        }
        let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
        if !fname.contains("ollama") || fname.contains("localai-guard") || fname.contains("exis") {
            continue;
        }
        let Ok(content) = fs::read_to_string(&path) else { continue; };
        let lc = content.to_lowercase();
        if lc.contains("ollama") && lc.contains("serve") {
            let plist_str = path.to_string_lossy().to_string();
            let label = Command::new("/usr/libexec/PlistBuddy")
                .args(["-c", "Print :Label", &plist_str])
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| {
                    path.file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("com.ollama.serve")
                        .to_string()
                });
            return Some((label, path));
        }
    }
    None
}

fn read_plist_env(plist: &Path, key: &str) -> String {
    let cmd = format!("Print :EnvironmentVariables:{}", key);
    let plist_str = plist.to_string_lossy().to_string();
    Command::new("/usr/libexec/PlistBuddy")
        .args(["-c", &cmd, &plist_str])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn write_plist_env(plist: &Path, key: &str, val: &str) {
    let plist_str = plist.to_string_lossy().to_string();
    let _ = Command::new("/usr/libexec/PlistBuddy")
        .args(["-c", "Add :EnvironmentVariables dict", &plist_str])
        .output();
    let set_cmd = format!("Set :EnvironmentVariables:{} {}", key, val);
    let ok = Command::new("/usr/libexec/PlistBuddy")
        .args(["-c", &set_cmd, &plist_str])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !ok {
        let add_cmd = format!("Add :EnvironmentVariables:{} string {}", key, val);
        let _ = Command::new("/usr/libexec/PlistBuddy")
            .args(["-c", &add_cmd, &plist_str])
            .output();
    }
}

#[tauri::command]
fn control_ollama(action: String) {
    if let Some((label, plist)) = find_ollama_launch_agent() {
        let domain = format!("gui/{}", current_uid());
        let target = format!("{}/{}", domain, label);
        let plist_str = plist.to_string_lossy().to_string();
        match action.as_str() {
            "start" => {
                let _ = Command::new("launchctl").args(["bootstrap", &domain, &plist_str]).output();
                let _ = Command::new("launchctl").args(["kickstart", &target]).output();
            }
            "stop" => {
                let _ = Command::new("launchctl").args(["bootout", &domain, &plist_str]).output();
                let _ = Command::new("osascript").args(["-e", "tell application \"Ollama\" to quit"]).output();
                let _ = Command::new("pkill").args(["-x", "ollama"]).output();
            }
            "restart" => {
                let _ = Command::new("launchctl").args(["bootout", &domain, &plist_str]).output();
                let _ = Command::new("osascript").args(["-e", "tell application \"Ollama\" to quit"]).output();
                let _ = Command::new("pkill").args(["-x", "ollama"]).output();
                thread::sleep(Duration::from_millis(800));
                let _ = Command::new("launchctl").args(["bootstrap", &domain, &plist_str]).output();
            }
            _ => {}
        }
        return;
    }

    match action.as_str() {
        "start" => { let _ = Command::new("open").args(["-a", "Ollama"]).spawn(); }
        "stop" => {
            let _ = Command::new("osascript").args(["-e", "tell application \"Ollama\" to quit"]).spawn();
            let _ = Command::new("pkill").args(["-x", "ollama"]).spawn();
        }
        "restart" => {
            let _ = Command::new("osascript").args(["-e", "tell application \"Ollama\" to quit"]).output();
            let _ = Command::new("pkill").args(["-x", "ollama"]).output();
            thread::sleep(Duration::from_millis(1000));
            let _ = Command::new("open").args(["-a", "Ollama"]).spawn();
        }
        _ => {}
    }
}

#[tauri::command]
fn get_ollama_tuning() -> OllamaTuning {
    let custom_plist = find_ollama_launch_agent().map(|(_, p)| p);
    let read_var = |key: &str| -> String {
        if let Some(ref p) = custom_plist {
            let v = read_plist_env(p, key);
            if !v.is_empty() {
                return v;
            }
        }
        read_launchctl_env(key)
    };
    let fa = read_var("OLLAMA_FLASH_ATTENTION");
    let kv = read_var("OLLAMA_KV_CACHE_TYPE");
    let ka = read_var("OLLAMA_KEEP_ALIVE");
    let ml = read_var("OLLAMA_MAX_LOADED_MODELS");
    let np = read_var("OLLAMA_NUM_PARALLEL");
    OllamaTuning {
        flash_attention: fa == "1" || fa.eq_ignore_ascii_case("true"),
        kv_cache_type: if kv.is_empty() { "f16".into() } else { kv },
        keep_alive: if ka.is_empty() { "5m".into() } else { ka },
        max_loaded_models: if ml.is_empty() { "1".into() } else { ml },
        num_parallel: if np.is_empty() { "1".into() } else { np },
    }
}

fn sanitize_ollama_tuning(tuning: &OllamaTuning) -> OllamaTuning {
    let kv_cache_type = match tuning.kv_cache_type.as_str() {
        "f16" | "q8_0" | "q4_0" => tuning.kv_cache_type.clone(),
        _ => "f16".into(),
    };
    let keep_alive = match tuning.keep_alive.as_str() {
        "0" | "5m" | "15m" | "30m" => tuning.keep_alive.clone(),
        _ => "5m".into(),
    };
    let max_loaded_models = match tuning.max_loaded_models.as_str() {
        "1" | "2" | "3" => tuning.max_loaded_models.clone(),
        _ => "1".into(),
    };
    let num_parallel = match tuning.num_parallel.as_str() {
        "1" | "2" | "4" => tuning.num_parallel.clone(),
        _ => "1".into(),
    };
    OllamaTuning {
        flash_attention: tuning.flash_attention,
        kv_cache_type,
        keep_alive,
        max_loaded_models,
        num_parallel,
    }
}

#[tauri::command]
fn set_ollama_tuning(tuning: OllamaTuning, restart_ollama: bool) -> OllamaTuning {
    let safe = sanitize_ollama_tuning(&tuning);
    let fa_val = if safe.flash_attention { "1" } else { "0" };
    let pairs = [
        ("OLLAMA_FLASH_ATTENTION", fa_val),
        ("OLLAMA_KV_CACHE_TYPE", safe.kv_cache_type.as_str()),
        ("OLLAMA_KEEP_ALIVE", safe.keep_alive.as_str()),
        ("OLLAMA_MAX_LOADED_MODELS", safe.max_loaded_models.as_str()),
        ("OLLAMA_NUM_PARALLEL", safe.num_parallel.as_str()),
    ];
    for (k, v) in pairs {
        let _ = Command::new("launchctl").args(["setenv", k, v]).output();
    }
    if let Some((_, plist)) = find_ollama_launch_agent() {
        for (k, v) in pairs {
            write_plist_env(&plist, k, v);
        }
    }
    if restart_ollama { control_ollama("restart".into()); }
    get_ollama_tuning()
}

#[tauri::command]
fn copy_text(text: String) {
    if let Ok(mut child) = Command::new("pbcopy").stdin(Stdio::piped()).spawn() {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        let _ = child.wait();
    }
}

#[tauri::command]
fn open_activity_monitor() {
    let _ = Command::new("open").args(["-a", "Activity Monitor"]).spawn();
}

#[tauri::command]
fn hide_window(app: tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
}

#[tauri::command]
fn quit_app(app: tauri::AppHandle) {
    apply_fan_auto_all();
    app.exit(0);
}

// ==================== MAIN ====================

fn main() {
    let initial_cfg = AppConfig::load();

    tauri::Builder::default()
        .manage(AppState {
            config: Mutex::new(initial_cfg.clone()),
            safety_override: Mutex::new(false),
            ai_boost_active: Mutex::new(false),
            thermal_guard: Mutex::new(ThermalGuardState::default()),
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            get_config,
            save_config,
            install_fan_helper,
            uninstall_fan_helper,
            set_launch_at_login,
            unload_ollama,
            clean_memory,
            quit_single_app,
            control_ollama,
            get_ollama_tuning,
            set_ollama_tuning,
            copy_text,
            open_activity_monitor,
            hide_window,
            quit_app
        ])
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            {
                let policy = if initial_cfg.show_dock_icon {
                    tauri::ActivationPolicy::Regular
                } else {
                    tauri::ActivationPolicy::Accessory
                };
                app.set_activation_policy(policy);
            }

            // Clean Native Right-Click Tray Menu (EN/TR)
            let is_en = initial_cfg.lang.eq_ignore_ascii_case("en");
            let show_i = MenuItem::with_id(app, "show", if is_en { "Show / Hide EXIS" } else { "EXIS'i Göster / Gizle" }, true, None::<&str>)?;
            let sep1 = PredefinedMenuItem::separator(app)?;
            let fan_auto = MenuItem::with_id(app, "fan_auto", if is_en { "Fan: Automatic (macOS)" } else { "Fan: Otomatik (macOS)" }, true, None::<&str>)?;
            let fan_ai = MenuItem::with_id(app, "fan_ai", if is_en { "Fan: Balanced Curve" } else { "Fan: Dengeli Eğri" }, true, None::<&str>)?;
            let fan_max = MenuItem::with_id(app, "fan_max", if is_en { "Fan: Full Blast" } else { "Fan: Tam Patlama" }, true, None::<&str>)?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let clean_i = MenuItem::with_id(app, "clean", if is_en { "Clean Memory (Background + AI)" } else { "Belleği Temizle (Arka Plan + AI)" }, true, None::<&str>)?;
            let unload_i = MenuItem::with_id(app, "unload", if is_en { "Unload Active AI Models" } else { "Aktif AI Modellerini Bellekten Temizle" }, true, None::<&str>)?;
            let sep3 = PredefinedMenuItem::separator(app)?;
            let prefs_i = MenuItem::with_id(app, "prefs", if is_en { "Preferences..." } else { "Tercihler..." }, true, None::<&str>)?;
            let act_i = MenuItem::with_id(app, "activity", if is_en { "Activity Monitor" } else { "Etkinlik Monitörü" }, true, None::<&str>)?;
            let sep4 = PredefinedMenuItem::separator(app)?;
            let quit_i = MenuItem::with_id(app, "quit", if is_en { "Quit EXIS" } else { "EXIS'i Kapat" }, true, None::<&str>)?;

            let tray_menu = Menu::with_items(
                app,
                &[
                    &show_i, &sep1,
                    &fan_auto, &fan_ai, &fan_max, &sep2,
                    &clean_i, &unload_i, &sep3,
                    &prefs_i, &act_i, &sep4,
                    &quit_i,
                ],
            )?;

            let tray_img = tauri::image::Image::new(
                include_bytes!("../icons/tray-template.rgba"),
                36,
                36,
            );
            let _tray = TrayIconBuilder::with_id("main-tray")
                .icon_templated(tray_img)
                .title("")
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| {
                    let set_preset = |pid: &str| {
                        let state = app.state::<AppState>();
                        let cfg = {
                            let mut g = state.config.lock().unwrap_or_else(|e| e.into_inner());
                            let mut next = g.clone();
                            next.active_preset_id = pid.to_string();
                            if let Err(err) = next.save() {
                                eprintln!("EXIS tray config save failed: {err}");
                            } else {
                                *g = next;
                            }
                            g.clone()
                        };
                        let handle = app.clone();
                        thread::spawn(move || {
                            let s = mac_hw::read_temp_sensors();
                            let f = mac_hw::read_fans();
                            let st = handle.state::<AppState>();
                            let mut guard = st.thermal_guard.lock().unwrap_or_else(|e| e.into_inner());
                            let _ = apply_fan_preset_tick(&cfg, &s, &f, false, false, &mut guard);
                        });
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.emit("force-refresh", ());
                        }
                    };
                    match event.id.as_ref() {
                        "show" => {
                            if let Some(win) = app.get_webview_window("main") {
                                if win.is_visible().unwrap_or(false) {
                                    let _ = win.hide();
                                } else {
                                    let _ = win.show();
                                    let _ = win.set_focus();
                                }
                            }
                        }
                        "fan_auto" => set_preset("auto"),
                        "fan_ai" => set_preset("ai_cool"),
                        "fan_max" => set_preset("max"),
                        "clean" => {
                            let handle = app.clone();
                            thread::spawn(move || {
                                let cfg = handle.state::<AppState>().config.lock().unwrap_or_else(|e| e.into_inner()).clone();
                                let snap = collect_snapshot(&cfg, false, false, "normal".into());
                                let names: Vec<String> = snap.cleanable_apps.into_iter().map(|a| a.name).collect();
                                let _ = clean_memory_impl(names, true);
                                if let Some(win) = handle.get_webview_window("main") {
                                    let _ = win.emit("force-refresh", ());
                                }
                            });
                        }
                        "unload" => {
                            thread::spawn(|| { let _ = unload_ollama_impl(); });
                        }
                        "prefs" => {
                            if let Some(win) = app.get_webview_window("main") {
                                let _ = win.show();
                                let _ = win.set_focus();
                                let _ = win.emit("open-tab", "prefs");
                            }
                        }
                        "activity" => {
                            let _ = Command::new("open").args(["-a", "Activity Monitor"]).spawn();
                        }
                        "quit" => {
                            apply_fan_auto_all();
                            app.exit(0);
                        }
                        _ => {}
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(win) = app.get_webview_window("main") {
                            if win.is_visible().unwrap_or(false) {
                                let _ = win.hide();
                            } else {
                                let _ = win.show();
                                let _ = win.set_focus();
                            }
                        }
                    }
                })
                .build(app)?;

            if let Some(win) = app.get_webview_window("main") {
                let win_clone = win.clone();
                win.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = win_clone.hide();
                    }
                });
            }

            // Independent Thermal Safety Controller (1s monotonic) decoupled from UI refresh & AI network I/O
            let shared_ai_active = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let shared_high_stress = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));

            let thermal_handle = app.handle().clone();
            let thermal_ai_flag = std::sync::Arc::clone(&shared_ai_active);
            let thermal_stress_flag = std::sync::Arc::clone(&shared_high_stress);
            thread::spawn(move || {
                let interval = Duration::from_secs(1);
                loop {
                    let tick_start = Instant::now();
                    let cfg = thermal_handle
                        .state::<AppState>()
                        .config
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .clone();
                    let sensors = mac_hw::read_temp_sensors();
                    let fans = mac_hw::read_fans();
                    let has_active_ai =
                        thermal_ai_flag.load(std::sync::atomic::Ordering::Relaxed);
                    let high_stress =
                        thermal_stress_flag.load(std::sync::atomic::Ordering::Relaxed);

                    let (safety, boost) = {
                        let st = thermal_handle.state::<AppState>();
                        let mut guard = st.thermal_guard.lock().unwrap_or_else(|e| e.into_inner());
                        apply_fan_preset_tick(
                            &cfg,
                            &sensors,
                            &fans,
                            has_active_ai,
                            high_stress,
                            &mut guard,
                        )
                    };
                    {
                        let st = thermal_handle.state::<AppState>();
                        *st.safety_override.lock().unwrap_or_else(|e| e.into_inner()) = safety;
                        *st.ai_boost_active.lock().unwrap_or_else(|e| e.into_inner()) = boost;
                    }
                    send_fan_watchdog_heartbeat();

                    let remaining = interval.saturating_sub(tick_start.elapsed());
                    thread::sleep(if remaining.is_zero() {
                        Duration::from_millis(50)
                    } else {
                        remaining
                    });
                }
            });

            // Background System / AI Telemetry & Menu Bar Tray Updater
            let handle = app.handle().clone();
            thread::spawn(move || {
                let mut sys = System::new().ok();
                loop {
                    if sys.is_none() {
                        sys = System::new().ok();
                    }
                    let cfg = handle
                        .state::<AppState>()
                        .config
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .clone();
                    let (ram_pct, high_stress) = if let Some(s) = sys.as_mut() {
                        s.refresh_memory();
                        s.refresh_cpu_usage();
                        let total = s.total_memory();
                        let used = s.used_memory();
                        let pct = if total > 0 {
                            (used as f64 / total as f64) * 100.0
                        } else {
                            0.0
                        };
                        (pct, s.global_cpu_usage() >= 75.0)
                    } else {
                        (0.0, false)
                    };
                    shared_high_stress.store(high_stress, std::sync::atomic::Ordering::Relaxed);

                    let loaded_count = fetch_ollama_loaded().map(|m| m.len()).unwrap_or(0);
                    let lm_active = fetch_lm_studio_models()
                        .map(|m| !m.is_empty())
                        .unwrap_or(false);
                    let other_ai_port = probe_port("llama.cpp", 8080).open
                        || probe_port("MLX", 8000).open
                        || probe_port("ComfyUI", 8188).open;
                    shared_ai_active.store(
                        loaded_count > 0 || lm_active || other_ai_port,
                        std::sync::atomic::Ordering::Relaxed,
                    );

                    let sensors = mac_hw::read_temp_sensors();
                    let fans = mac_hw::read_fans();
                    let cpu_temp = sensors
                        .iter()
                        .find(|s| s.name == "CPU Core Average")
                        .map(|s| s.temp_c)
                        .or_else(|| sensors.first().map(|s| s.temp_c));
                    let fan_rpm = fans.first().map(|f| f.current_rpm);

                    let title = format_tray_title(
                        &cfg,
                        ram_pct,
                        cpu_temp,
                        fan_rpm,
                        loaded_count + usize::from(lm_active),
                    );
                    if let Some(tray) = handle.tray_by_id("main-tray") {
                        let _ = tray.set_title(Some(&title));
                    }
                    thread::sleep(Duration::from_secs(cfg.refresh_secs.max(2)));
                }
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running EXIS");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mem_pressure_returns_unknown_for_unreadable_or_invalid_values() {
        assert_eq!(parse_mem_pressure("1"), "Normal");
        assert_eq!(parse_mem_pressure("2"), "Uyarı");
        assert_eq!(parse_mem_pressure("4"), "Kritik");
        assert_eq!(parse_mem_pressure(""), "Bilinmiyor");
        assert_eq!(parse_mem_pressure("0"), "Bilinmiyor");
        assert_eq!(parse_mem_pressure("99"), "Bilinmiyor");
    }

    #[test]
    fn ai_health_body_rejects_unrelated_http_services() {
        assert!(is_valid_ai_health_body(8080, r#"{"status":"ok"}"#));
        assert!(!is_valid_ai_health_body(8080, "<html><body>Nginx</body></html>"));
        assert!(is_valid_ai_health_body(8000, r#"{"object":"list","data":[]}"#));
        assert!(!is_valid_ai_health_body(8000, "Directory listing for /"));
        assert!(is_valid_ai_health_body(8188, r#"{"system":{"os":"posix"},"devices":[]}"#));
        assert!(!is_valid_ai_health_body(8188, "404 Not Found"));
    }

    #[test]
    fn launchctl_disabled_parser_detects_disabled_login_item() {
        let sample = r#"disabled services = {
    "com.mduhanfindikci.exis" => disabled
    "com.other.app" => enabled
}"#;
        assert!(is_service_disabled_in_launchctl(sample, "com.mduhanfindikci.exis"));
        assert!(!is_service_disabled_in_launchctl(sample, "com.other.app"));
        assert!(!is_service_disabled_in_launchctl(sample, "com.missing.app"));
    }

    #[test]
    fn gpu_parser_handles_missing_sensor_without_panic() {
        let g = super::parse_ioreg_gpu_output("", Some(1_700_000_000));
        assert_eq!(g.model, "Apple Silicon GPU");
        assert_eq!(g.utilization_pct, None);
        assert_eq!(g.unified_mem_bytes, None);
        assert_eq!(g.updated_at_epoch, Some(1_700_000_000));
    }

    #[test]
    fn gpu_parser_missing_utilization_is_none_not_zero() {
        let raw = "\"model\" = <\"Apple M4\">\n\"PerformanceStatistics\" = {\"In use system memory\"=2147483648}";
        let g = super::parse_ioreg_gpu_output(raw, Some(100));
        assert_eq!(g.model, "Apple M4");
        assert_eq!(g.utilization_pct, None);
        assert_eq!(g.unified_mem_bytes, Some(2_147_483_648));
    }

    #[test]
    fn gpu_parser_reads_m1_to_m4_performance_statistics_dict() {
        let raw = r#"
          +-o AGXAcceleratorG16G  <class AGXAcceleratorG16G>
            {
              "model" = <"Apple M4 Pro">
              "PerformanceStatistics" = {"Device Utilization %"=42,"In use system memory"=1073741824,"Renderer Utilization %"=18}
            }
        "#;
        let g = super::parse_ioreg_gpu_output(raw, Some(555));
        assert_eq!(g.model, "Apple M4 Pro");
        assert_eq!(g.utilization_pct, Some(42.0));
        assert_eq!(g.unified_mem_bytes, Some(1_073_741_824));
        assert_eq!(g.updated_at_epoch, Some(555));
    }

    #[test]
    fn gpu_parser_converts_vram_mb_fallback_to_bytes() {
        let raw = "\"model\" = \"Apple M2\"\n\"GPU Activity(%)\" = 63.5\n\"VRAM,totalMB\" = 4096\n";
        let g = super::parse_ioreg_gpu_output(raw, None);
        assert_eq!(g.model, "Apple M2");
        assert_eq!(g.utilization_pct, Some(63.5));
        assert_eq!(g.unified_mem_bytes, Some(4096 * 1024 * 1024));
    }

    #[test]
    fn gpu_parser_rejects_corrupt_or_negative_values() {
        let raw = "\"PerformanceStatistics\" = {\"Device Utilization %\"=-12,\"In use system memory\"=99abc}";
        let g = super::parse_ioreg_gpu_output(raw, Some(1));
        assert_eq!(g.utilization_pct, None);
        assert_eq!(g.unified_mem_bytes, None);
    }

    #[test]
    fn gpu_parser_clamps_out_of_range_utilization() {
        let raw = "\"PerformanceStatistics\" = {\"Device Utilization %\"=145}";
        let g = super::parse_ioreg_gpu_output(raw, Some(1));
        assert_eq!(g.utilization_pct, Some(100.0));
    }

    #[test]
    fn ollama_tuning_rejects_untrusted_values() {
        let dirty = OllamaTuning {
            flash_attention: true,
            kv_cache_type: "q8_0; rm -rf /".into(),
            keep_alive: "999h".into(),
            max_loaded_models: "99".into(),
            num_parallel: "-1".into(),
        };
        let clean = sanitize_ollama_tuning(&dirty);
        assert!(clean.flash_attention);
        assert_eq!(clean.kv_cache_type, "f16");
        assert_eq!(clean.keep_alive, "5m");
        assert_eq!(clean.max_loaded_models, "1");
        assert_eq!(clean.num_parallel, "1");
    }

    #[test]
    fn closable_app_returns_canonical_allowlisted_name_only() {
        assert_eq!(canonical_closable_app("google chrome"), Some("Google Chrome"));
        assert_eq!(canonical_closable_app("Safari\" to do shell script"), None);
        assert_eq!(canonical_closable_app("Finder"), None);
    }

    #[test]
    fn config_sanitization_clamps_bounds_and_keeps_auto_preset() {
        let mut cfg = AppConfig {
            lang: "de".into(),
            refresh_secs: 0,
            swap_alert_gb: f64::NAN,
            presets: vec![FanPreset {
                id: "bad".into(),
                name: "".into(),
                mode: "shell".into(),
                fixed_rpm: 10,
                sensor_name: "CPU Core Average".into(),
                start_temp: 95.0,
                max_temp: 20.0,
                builtin: false,
            }],
            active_preset_id: "nonexistent".into(),
            ..AppConfig::default()
        };
        sanitize_config(&mut cfg);
        assert_eq!(cfg.lang, "tr");
        assert_eq!(cfg.refresh_secs, 2);
        assert_eq!(cfg.swap_alert_gb, 1.5);
        assert_eq!(cfg.active_preset_id, "auto");
        assert!(cfg.presets.iter().any(|p| p.id == "auto"));
        let bad = cfg.presets.iter().find(|p| p.id == "bad").unwrap();
        assert_eq!(bad.mode, "auto");
        assert_eq!(bad.fixed_rpm, 800);
        assert!(bad.max_temp >= bad.start_temp + 5.0);
    }

    #[test]
    fn thermal_guard_ignores_normal_gaming_temps_up_to_90c() {
        let mut st = ThermalGuardState::default();
        assert_eq!(evaluate_thermal_guard(&mut st, true, "soft", 86.0, 1500, 1000, 4900), None);
        assert_eq!(evaluate_thermal_guard(&mut st, true, "soft", 90.0, 1500, 1000, 4900), None);
        assert_eq!(st.phase, ThermalPhase::Normal);
    }

    #[test]
    fn thermal_guard_ramps_gradually_and_holds_2000_rpm_floor() {
        let mut st = ThermalGuardState::default();
        // 95C triggers soft ramp starting at 2000 RPM (not 4900!)
        assert_eq!(evaluate_thermal_guard(&mut st, true, "soft", 95.0, 1500, 1000, 4900), Some(2000));
        assert_eq!(st.phase, ThermalPhase::Ramping);
        // Still hot -> steps +300 RPM
        assert_eq!(evaluate_thermal_guard(&mut st, true, "soft", 95.5, 2000, 1000, 4900), Some(2300));
        assert_eq!(evaluate_thermal_guard(&mut st, true, "soft", 93.5, 2300, 1000, 4900), Some(2600));
        // Cooling between 86C and 93C -> holds 2600 RPM without overshooting
        assert_eq!(evaluate_thermal_guard(&mut st, true, "soft", 90.0, 2600, 1000, 4900), Some(2600));
        // Reaches cool target (86C) -> settles into 2000 RPM equilibrium floor
        assert_eq!(evaluate_thermal_guard(&mut st, true, "soft", 86.0, 2600, 1000, 4900), Some(2000));
        assert_eq!(st.phase, ThermalPhase::HoldingFloor);
        // Stays on 2000 RPM floor while load continues around 78C
        assert_eq!(evaluate_thermal_guard(&mut st, true, "soft", 78.0, 2000, 1000, 4900), Some(2000));
        // Drops to 70C -> workload done, returns to user profile
        assert_eq!(evaluate_thermal_guard(&mut st, true, "soft", 70.0, 2000, 1000, 4900), None);
        assert_eq!(st.phase, ThermalPhase::Normal);
    }

    #[test]
    fn thermal_guard_enforces_100c_emergency_with_hysteresis() {
        let mut st = ThermalGuardState::default();
        assert_eq!(evaluate_thermal_guard(&mut st, true, "late", 100.0, 1800, 1000, 4900), Some(4900));
        assert_eq!(st.phase, ThermalPhase::Emergency);
        // Hysteresis keeps emergency above 95C
        assert_eq!(evaluate_thermal_guard(&mut st, true, "late", 96.0, 4900, 1000, 4900), Some(4900));
        // Below 95C transitions smoothly to ramping down
        assert_eq!(evaluate_thermal_guard(&mut st, true, "late", 94.0, 4900, 1000, 4900), Some(4600));
        assert_eq!(st.phase, ThermalPhase::Ramping);
        // At 88C (late cool target) settles to 2000 RPM floor
        assert_eq!(evaluate_thermal_guard(&mut st, true, "late", 88.0, 4600, 1000, 4900), Some(2000));
        assert_eq!(st.phase, ThermalPhase::HoldingFloor);
    }

    #[test]
    fn auto_switch_mode_enforces_single_exclusive_selection() {
        let mut cfg = AppConfig {
            ai_auto_cool: true,
            stress_auto_cool: true,
            auto_switch_mode: "invalid".into(),
            thermal_guard_mode: "malicious".into(),
            ..AppConfig::default()
        };
        sanitize_config(&mut cfg);
        assert_eq!(cfg.auto_switch_mode, "stress");
        assert!(!cfg.ai_auto_cool);
        assert!(cfg.stress_auto_cool);
        assert_eq!(cfg.thermal_guard_mode, "soft");
    }

    #[test]
    fn thermal_guard_disabled_skips_soft_ramp_but_keeps_100c_emergency() {
        let mut st = ThermalGuardState::default();
        // Disabled: 96C does not trigger soft ramp
        assert_eq!(evaluate_thermal_guard(&mut st, false, "soft", 96.0, 1500, 1000, 4900), None);
        assert_eq!(st.phase, ThermalPhase::Normal);
        // Mandatory 100C hard emergency still engages
        assert_eq!(evaluate_thermal_guard(&mut st, false, "soft", 100.0, 1500, 1000, 4900), Some(4900));
        assert_eq!(st.phase, ThermalPhase::Emergency);
        // Below 95C returns cleanly to Normal without holding floor
        assert_eq!(evaluate_thermal_guard(&mut st, false, "soft", 94.0, 4900, 1000, 4900), None);
        assert_eq!(st.phase, ThermalPhase::Normal);
    }

    fn sample_fans_dual() -> Vec<FanInfo> {
        vec![
            FanInfo { name: "Fan 0".into(), current_rpm: 1500, min_rpm: 1000, max_rpm: 4900 },
            FanInfo { name: "Fan 1".into(), current_rpm: 1800, min_rpm: 1500, max_rpm: 6200 },
        ]
    }

    fn sample_sensor(name: &str, category: &str, temp_c: f64) -> TempSensor {
        TempSensor { name: name.into(), category: category.into(), icon: "cpu".into(), temp_c }
    }

    #[test]
    fn sensor_loss_triggers_fail_safe_auto_in_fixed_mode() {
        let mut cfg = AppConfig::default();
        cfg.presets.push(FanPreset {
            id: "fixed_low".into(),
            name: "Low".into(),
            mode: "fixed".into(),
            fixed_rpm: 1200,
            sensor_name: String::new(),
            start_temp: 50.0,
            max_temp: 85.0,
            builtin: false,
        });
        cfg.active_preset_id = "fixed_low".into();
        let fans = sample_fans_dual();
        let mut st = ThermalGuardState::default();

        let plan = plan_fan_tick(&cfg, &[], &fans, false, false, &mut st);
        assert_eq!(plan.action, FanAction::AutoAll);
        assert!(plan.safety_active);
        assert_eq!(st.phase, ThermalPhase::SensorFault);
    }

    #[test]
    fn corrupt_sensor_values_trigger_fail_safe_auto() {
        let mut cfg = AppConfig::default();
        cfg.presets.push(FanPreset {
            id: "fixed_low".into(),
            name: "Low".into(),
            mode: "fixed".into(),
            fixed_rpm: 1400,
            sensor_name: String::new(),
            start_temp: 50.0,
            max_temp: 85.0,
            builtin: false,
        });
        cfg.active_preset_id = "fixed_low".into();
        let fans = sample_fans_dual();
        let corrupt = vec![
            sample_sensor("CPU Core Average", "CPU", 0.0),
            sample_sensor("GPU Cluster Average", "GPU", 240.0),
        ];
        let mut st = ThermalGuardState::default();

        let plan = plan_fan_tick(&cfg, &corrupt, &fans, false, false, &mut st);
        assert_eq!(plan.action, FanAction::AutoAll);
        assert!(plan.safety_active);
        assert_eq!(st.phase, ThermalPhase::SensorFault);
    }

    #[test]
    fn missing_target_sensor_in_curve_mode_never_uses_50c_fallback() {
        let mut cfg = AppConfig::default();
        cfg.presets.push(FanPreset {
            id: "curve_ssd".into(),
            name: "SSD".into(),
            mode: "sensor".into(),
            fixed_rpm: 2000,
            sensor_name: "NAND / SSD".into(),
            start_temp: 45.0,
            max_temp: 80.0,
            builtin: false,
        });
        cfg.active_preset_id = "curve_ssd".into();
        let fans = sample_fans_dual();
        let sensors = vec![
            sample_sensor("CPU Core Average", "CPU", 62.0),
            sample_sensor("NAND / SSD", "SSD", f64::NAN),
        ];
        let mut st = ThermalGuardState::default();

        let plan = plan_fan_tick(&cfg, &sensors, &fans, false, false, &mut st);
        assert_eq!(plan.action, FanAction::AutoAll);
        assert!(plan.safety_active);
        assert_eq!(st.phase, ThermalPhase::SensorFault);
    }

    #[test]
    fn sensor_recovery_restores_normal_preset_control() {
        let mut cfg = AppConfig::default();
        cfg.presets.push(FanPreset {
            id: "fixed_mid".into(),
            name: "Mid".into(),
            mode: "fixed".into(),
            fixed_rpm: 2400,
            sensor_name: String::new(),
            start_temp: 50.0,
            max_temp: 85.0,
            builtin: false,
        });
        cfg.active_preset_id = "fixed_mid".into();
        let fans = sample_fans_dual();
        let mut st = ThermalGuardState::default();

        let fault = plan_fan_tick(&cfg, &[], &fans, false, false, &mut st);
        assert_eq!(fault.action, FanAction::AutoAll);
        assert_eq!(st.phase, ThermalPhase::SensorFault);

        let healthy = vec![sample_sensor("CPU Core Average", "CPU", 58.0)];
        let recovered = plan_fan_tick(&cfg, &healthy, &fans, false, false, &mut st);
        assert_eq!(recovered.action, FanAction::SetFans(vec![(0, 2400), (1, 2400)]));
        assert!(!recovered.safety_active);
        assert_eq!(st.phase, ThermalPhase::Normal);
    }

    #[test]
    fn multi_fan_emergency_uses_each_fans_own_max_rpm() {
        let cfg = AppConfig::default();
        let fans = sample_fans_dual();
        let hot = vec![sample_sensor("CPU Core Average", "CPU", 101.0)];
        let mut st = ThermalGuardState::default();

        let plan = plan_fan_tick(&cfg, &hot, &fans, false, false, &mut st);
        assert_eq!(plan.action, FanAction::SetFans(vec![(0, 4900), (1, 6200)]));
        assert!(plan.safety_active);
        assert_eq!(st.phase, ThermalPhase::Emergency);
    }

    #[test]
    fn multi_fan_ramping_scales_within_each_fans_bounds() {
        let cfg = AppConfig::default();
        let fans = sample_fans_dual();
        let warm = vec![sample_sensor("CPU Core Average", "CPU", 95.0)];
        let mut st = ThermalGuardState::default();

        let plan = plan_fan_tick(&cfg, &warm, &fans, false, false, &mut st);
        match plan.action {
            FanAction::SetFans(targets) => {
                assert_eq!(targets.len(), 2);
                assert_eq!(targets[0], (0, 2000));
                assert!(targets[1].1 >= 1500 && targets[1].1 <= 6200);
                assert!(targets[1].1 > 2000, "Fan 1 should scale above Fan 0 absolute RPM");
            }
            other => panic!("Expected SetFans, got {:?}", other),
        }
        assert_eq!(st.phase, ThermalPhase::Ramping);
    }
}
