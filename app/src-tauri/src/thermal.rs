use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ThermalPhase {
    Normal,
    Ramping,
    HoldingFloor,
    Emergency,
    SensorFault,
    HelperError,
}

impl ThermalPhase {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            ThermalPhase::Normal => "normal",
            ThermalPhase::Ramping => "ramping",
            ThermalPhase::HoldingFloor => "holding",
            ThermalPhase::Emergency => "emergency",
            ThermalPhase::SensorFault => "sensor_fault",
            ThermalPhase::HelperError => "helper_error",
        }
    }

    pub(crate) fn to_u8(self) -> u8 {
        match self {
            ThermalPhase::Normal => 0,
            ThermalPhase::Ramping => 1,
            ThermalPhase::HoldingFloor => 2,
            ThermalPhase::Emergency => 3,
            ThermalPhase::SensorFault => 4,
            ThermalPhase::HelperError => 5,
        }
    }

    pub(crate) fn from_u8(code: u8) -> Self {
        match code {
            1 => ThermalPhase::Ramping,
            2 => ThermalPhase::HoldingFloor,
            3 => ThermalPhase::Emergency,
            4 => ThermalPhase::SensorFault,
            5 => ThermalPhase::HelperError,
            _ => ThermalPhase::Normal,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ThermalGuardState {
    pub(crate) phase: ThermalPhase,
    pub(crate) current_rpm: u32,
    pub(crate) applied_auto_verified: bool,
}

impl Default for ThermalGuardState {
    fn default() -> Self {
        Self {
            phase: ThermalPhase::Normal,
            current_rpm: 0,
            applied_auto_verified: false,
        }
    }
}

pub(crate) fn should_run_auto_all(guard_state: &ThermalGuardState, safety_active: bool) -> bool {
    !guard_state.applied_auto_verified || safety_active
}

// ==================== FAN HELPER EXECUTION ====================

static FAN_WATCHDOG: std::sync::OnceLock<Mutex<Option<std::process::Child>>> =
    std::sync::OnceLock::new();

pub(crate) fn watchdog_slot() -> &'static Mutex<Option<std::process::Child>> {
    FAN_WATCHDOG.get_or_init(|| Mutex::new(None))
}

pub(crate) fn is_fan_helper_installed() -> bool {
    fs::symlink_metadata(HELPER_INSTALL_PATH).is_ok()
}

pub(crate) fn is_fan_helper_outdated() -> bool {
    if !is_fan_helper_installed() {
        return false;
    }
    let Some(bundled) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("exis-fan-helper")))
    else {
        return false;
    };
    let (Ok(b_meta), Ok(i_meta)) = (fs::metadata(&bundled), fs::metadata(HELPER_INSTALL_PATH)) else {
        return false;
    };

    #[cfg(unix)]
    let i_mode = {
        use std::os::unix::fs::MetadataExt;
        let m = i_meta.mode();
        // Treat world-readable/executable legacy 4755 helper as outdated so user is prompted to tighten to 4750
        if (m & 0o007) != 0 {
            return true;
        }
        m
    };
    #[cfg(not(unix))]
    let i_mode: u32 = 0;

    if b_meta.len() != i_meta.len() {
        return true;
    }

    type HelperCacheKey = (u64, Option<std::time::SystemTime>, u64, Option<std::time::SystemTime>, u32);
    static CACHE: std::sync::OnceLock<Mutex<Option<(HelperCacheKey, bool)>>> =
        std::sync::OnceLock::new();
    let key: HelperCacheKey = (
        b_meta.len(),
        b_meta.modified().ok(),
        i_meta.len(),
        i_meta.modified().ok(),
        i_mode,
    );
    let slot = CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = slot.lock() {
        if let Some((cached_key, cached_val)) = &*guard {
            if *cached_key == key {
                return *cached_val;
            }
        }
    }

    let outdated = match (fs::read(&bundled), fs::read(HELPER_INSTALL_PATH)) {
        (Ok(b), Ok(i)) => b != i,
        _ => false,
    };
    if let Ok(mut guard) = slot.lock() {
        *guard = Some((key, outdated));
    }
    outdated
}

pub(crate) fn is_fan_helper_ready() -> bool {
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

/// Strict allowlist of arguments passed to `run_fan_helper`.
pub(crate) fn is_fan_helper_arg_allowed(args: &[&str]) -> bool {
    match args {
        ["auto-all"] => true,
        ["auto", idx] => idx.parse::<u8>().is_ok_and(|i| i < 4),
        ["set", idx, rpm] => {
            idx.parse::<u8>().is_ok_and(|i| i < 4)
                && rpm.parse::<u32>().is_ok_and(|r| (800..=10_000).contains(&r))
        }
        _ => false,
    }
}

const WATCHDOG_HEARTBEAT_TIMEOUT_MS: u64 = 10_000;

pub(crate) fn ensure_fan_watchdog() {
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

fn reap_watchdog_child(mut child: std::process::Child) {
    // Drop stdin first so a setuid-root watchdog wakes on POLLHUP and exits cleanly
    // without relying on SIGKILL (which returns EPERM across privilege boundaries).
    drop(child.stdin.take());
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.try_wait();
}

pub(crate) fn send_fan_watchdog_heartbeat() {
    use std::io::Write as _;
    let dead_child = if let Ok(mut guard) = watchdog_slot().lock() {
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
        if drop_dead { guard.take() } else { None }
    } else {
        None
    };
    if let Some(child) = dead_child {
        reap_watchdog_child(child);
    }
}

pub(crate) fn stop_fan_watchdog() {
    let child = watchdog_slot().lock().ok().and_then(|mut guard| guard.take());
    if let Some(child) = child {
        reap_watchdog_child(child);
    }
}

pub(crate) fn run_fan_helper(args: &[&str]) -> bool {
    if !is_fan_helper_arg_allowed(args) {
        return false;
    }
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

pub(crate) fn is_valid_temp_c(t: f64) -> bool {
    t.is_finite() && (MIN_VALID_TEMP_C..=MAX_VALID_TEMP_C).contains(&t)
}


pub(crate) fn apply_fan_auto_all() -> bool {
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

pub(crate) fn thermal_guard_thresholds(mode: &str) -> (f64, f64, f64) {
    match mode {
        "balanced" => (90.0, 82.0, 68.0),
        "late" => (98.0, 88.0, 72.0),
        _ => (95.0, 86.0, 70.0), // "soft" default
    }
}

pub(crate) fn compute_chip_avg_temp(sensors: &[TempSensor]) -> Option<f64> {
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

pub(crate) fn per_fan_guard_rpm(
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

pub(crate) fn evaluate_thermal_guard(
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
pub(crate) enum FanAction {
    AutoAll,
    SetFans(Vec<(usize, u32)>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FanTickPlan {
    pub(crate) action: FanAction,
    pub(crate) safety_active: bool,
    pub(crate) ai_boost: bool,
}

pub(crate) fn plan_fan_tick(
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

pub(crate) fn apply_fan_preset_tick(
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
        guard_state.applied_auto_verified = false;
        return (false, false);
    }

    let plan = plan_fan_tick(cfg, sensors, fans, has_active_ai, high_stress, guard_state);
    match plan.action {
        FanAction::AutoAll => {
            if should_run_auto_all(guard_state, plan.safety_active) {
                if !apply_fan_auto_all() {
                    guard_state.applied_auto_verified = false;
                    guard_state.phase = ThermalPhase::HelperError;
                    guard_state.current_rpm = 0;
                    return (true, false);
                }
                guard_state.applied_auto_verified = !plan.safety_active;
            }
        }
        FanAction::SetFans(targets) => {
            guard_state.applied_auto_verified = false;
            let mut all_ok = true;
            for (i, rpm) in targets {
                if !run_fan_helper(&["set", &i.to_string(), &rpm.to_string()]) {
                    all_ok = false;
                }
            }
            if !all_ok {
                let _ = apply_fan_auto_all();
                guard_state.applied_auto_verified = false;
                guard_state.phase = ThermalPhase::HelperError;
                guard_state.current_rpm = 0;
                return (true, false);
            }
        }
    }

    (plan.safety_active, plan.ai_boost)
}
