#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod gpu;
mod config;
use config::{AppConfig, sanitize_config};
mod mac_hw;
mod models;
pub(crate) use models::*;
mod thermal;
use thermal::*;
mod ai;
use ai::*;
mod system;
use system::*;
mod commands;
use commands::*;
use gpu::{read_apple_gpu_telemetry};

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use sysinfo::{Disks, System};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, State, WindowEvent};

const HELPER_INSTALL_PATH: &str = "/Library/Application Support/EXIS/exis-fan-helper";

struct AppState {
    config: Mutex<AppConfig>,
    safety_override: AtomicBool,
    ai_boost_active: AtomicBool,
    thermal_phase: AtomicU8,
    ai_active: Arc<AtomicBool>,
    thermal_guard: Mutex<ThermalGuardState>,
}

// ==================== MAIN ====================

fn main() {
    let initial_cfg = AppConfig::load();
    let shared_ai_active = Arc::new(AtomicBool::new(false));
    let state_ai_active = Arc::clone(&shared_ai_active);

    tauri::Builder::default()
        .manage(AppState {
            config: Mutex::new(initial_cfg.clone()),
            safety_override: AtomicBool::new(false),
            ai_boost_active: AtomicBool::new(false),
            thermal_phase: AtomicU8::new(ThermalPhase::Normal.to_u8()),
            ai_active: state_ai_active,
            thermal_guard: Mutex::new(ThermalGuardState::default()),
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            get_config,
            get_app_version,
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
            restore_ollama_plist_backup,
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
                            let (s, f) = mac_hw::read_cached_hw_or_live(Duration::from_secs(2));
                            let st = handle.state::<AppState>();
                            let has_ai = st.ai_active.load(Ordering::Relaxed);
                            let (safety, boost, phase) = {
                                let mut guard = st.thermal_guard.lock().unwrap_or_else(|e| e.into_inner());
                                let (safety, boost) = apply_fan_preset_tick(&cfg, &s, &f, has_ai, false, &mut guard);
                                (safety, boost, guard.phase)
                            };
                            st.safety_override.store(safety, Ordering::Relaxed);
                            st.ai_boost_active.store(boost, Ordering::Relaxed);
                            st.thermal_phase.store(phase.to_u8(), Ordering::Relaxed);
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
                            if let Some(win) = app.get_webview_window("main") {
                                let _ = win.show();
                                let _ = win.set_focus();
                                let _ = win.emit("open-clean-modal", ());
                            }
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
                            open_activity_monitor();
                        }
                        "quit" => {
                            let handle = app.clone();
                            thread::spawn(move || {
                                let _ = apply_fan_auto_all();
                                handle.exit(0);
                            });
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
            let shared_high_stress = Arc::new(AtomicBool::new(false));

            let thermal_handle = app.handle().clone();
            let thermal_ai_flag = Arc::clone(&shared_ai_active);
            let thermal_stress_flag = Arc::clone(&shared_high_stress);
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
                    let (sensors, fans) = mac_hw::refresh_and_cache_hw();
                    let has_active_ai = thermal_ai_flag.load(Ordering::Relaxed);
                    let high_stress = thermal_stress_flag.load(Ordering::Relaxed);

                    let (safety, boost, phase) = {
                        let st = thermal_handle.state::<AppState>();
                        let mut guard = st.thermal_guard.lock().unwrap_or_else(|e| e.into_inner());
                        let (safety, boost) = apply_fan_preset_tick(
                            &cfg,
                            &sensors,
                            &fans,
                            has_active_ai,
                            high_stress,
                            &mut guard,
                        );
                        (safety, boost, guard.phase)
                    };
                    {
                        let st = thermal_handle.state::<AppState>();
                        st.safety_override.store(safety, Ordering::Relaxed);
                        st.ai_boost_active.store(boost, Ordering::Relaxed);
                        st.thermal_phase.store(phase.to_u8(), Ordering::Relaxed);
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
            let tray_ai_flag = Arc::clone(&shared_ai_active);
            thread::spawn(move || {
                let mut sys = System::new().ok();
                let mut last_title: Option<String> = None;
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
                    shared_high_stress.store(high_stress, Ordering::Relaxed);

                    let need_ai_probe = cfg.bar_show_ai || cfg.auto_switch_mode == "ai";
                    let (loaded_count, lm_active, other_ai_port) = if need_ai_probe {
                        probe_active_ai_summary()
                    } else {
                        (0, false, false)
                    };
                    tray_ai_flag.store(
                        loaded_count > 0 || lm_active || other_ai_port,
                        Ordering::Relaxed,
                    );

                    // Reuse <2s fresh hardware reading from the 1s thermal thread (zero extra SMC/IOHID IPC)
                    let (sensors, fans) = mac_hw::read_cached_hw_or_live(Duration::from_secs(2));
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
                    if last_title.as_deref() != Some(title.as_str()) {
                        if let Some(tray) = handle.tray_by_id("main-tray") {
                            let _ = tray.set_title(Some(&title));
                        }
                        last_title = Some(title);
                    }
                    thread::sleep(Duration::from_secs(cfg.refresh_secs.max(2)));
                }
            });

            Ok(())
        })
        .build(tauri::generate_context!())
        .map_or_else(
            |err| {
                eprintln!("EXIS startup error: {err}");
                std::process::exit(1);
            },
            |app| {
                app.run(|_app_handle, event| {
                    if matches!(event, tauri::RunEvent::Exit) {
                        apply_fan_auto_all();
                    }
                });
            },
        );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::FanPreset;
    use crate::gpu::parse_ioreg_gpu_output;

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
        let g = parse_ioreg_gpu_output("", Some(1_700_000_000));
        assert_eq!(g.model, "Apple Silicon GPU");
        assert_eq!(g.utilization_pct, None);
        assert_eq!(g.unified_mem_bytes, None);
        assert_eq!(g.updated_at_epoch, Some(1_700_000_000));
    }

    #[test]
    fn gpu_parser_missing_utilization_is_none_not_zero() {
        let raw = "\"model\" = <\"Apple M4\">\n\"PerformanceStatistics\" = {\"In use system memory\"=2147483648}";
        let g = parse_ioreg_gpu_output(raw, Some(100));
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
        let g = parse_ioreg_gpu_output(raw, Some(555));
        assert_eq!(g.model, "Apple M4 Pro");
        assert_eq!(g.utilization_pct, Some(42.0));
        assert_eq!(g.unified_mem_bytes, Some(1_073_741_824));
        assert_eq!(g.updated_at_epoch, Some(555));
    }

    #[test]
    fn gpu_parser_converts_vram_mb_fallback_to_bytes() {
        let raw = "\"model\" = \"Apple M2\"\n\"GPU Activity(%)\" = 63.5\n\"VRAM,totalMB\" = 4096\n";
        let g = parse_ioreg_gpu_output(raw, None);
        assert_eq!(g.model, "Apple M2");
        assert_eq!(g.utilization_pct, Some(63.5));
        assert_eq!(g.unified_mem_bytes, Some(4096 * 1024 * 1024));
    }

    #[test]
    fn gpu_parser_rejects_corrupt_or_negative_values() {
        let raw = "\"PerformanceStatistics\" = {\"Device Utilization %\"=-12,\"In use system memory\"=99abc}";
        let g = parse_ioreg_gpu_output(raw, Some(1));
        assert_eq!(g.utilization_pct, None);
        assert_eq!(g.unified_mem_bytes, None);
    }

    #[test]
    fn gpu_parser_clamps_out_of_range_utilization() {
        let raw = "\"PerformanceStatistics\" = {\"Device Utilization %\"=145}";
        let g = parse_ioreg_gpu_output(raw, Some(1));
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
            has_plist_backup: false,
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

    #[test]
    fn production_commands_use_absolute_paths_only() {
        let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let files = [
            "ai.rs",
            "commands.rs",
            "config.rs",
            "gpu.rs",
            "mac_hw.rs",
            "main.rs",
            "models.rs",
            "system.rs",
            "thermal.rs",
            "bin/fan_helper.rs",
        ];
        for rel in files {
            let content = fs::read_to_string(src_dir.join(rel))
                .unwrap_or_else(|e| panic!("failed to read {}: {}", rel, e));
            let prod = content.split("#[cfg(test)]\nmod tests").next().unwrap_or("");
            for (idx, line) in prod.lines().enumerate() {
                if let Some(pos) = line.find("Command::new(\"") {
                    let arg = &line[pos + "Command::new(\"".len()..];
                    assert!(
                        arg.starts_with('/'),
                        "relative Command::new binary in {}:{}: {}",
                        rel,
                        idx + 1,
                        line.trim()
                    );
                }
            }
        }
    }

    #[test]
    fn production_code_has_no_unwrap_or_expect() {
        let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let files = [
            "ai.rs",
            "commands.rs",
            "config.rs",
            "gpu.rs",
            "mac_hw.rs",
            "main.rs",
            "models.rs",
            "system.rs",
            "thermal.rs",
            "bin/fan_helper.rs",
        ];
        for rel in files {
            let content = fs::read_to_string(src_dir.join(rel))
                .unwrap_or_else(|e| panic!("failed to read {}: {}", rel, e));
            let prod = content.split("#[cfg(test)]\nmod tests").next().unwrap_or("");
            for (idx, line) in prod.lines().enumerate() {
                let code = line.split("//").next().unwrap_or("");
                assert!(
                    !code.contains(".unwrap(") && !code.contains(".expect("),
                    "panic-prone unwrap/expect in {}:{}: {}",
                    rel,
                    idx + 1,
                    line.trim()
                );
            }
        }
    }

    #[test]
    fn xml_escape_escapes_plist_special_characters() {
        assert_eq!(
            xml_escape("/Applications/EXIS & <Test> \"App\"'s/exis"),
            "/Applications/EXIS &amp; &lt;Test&gt; &quot;App&quot;&apos;s/exis"
        );
    }

    #[test]
    fn scanner_covers_full_production_main_rs() {
        let main_rs = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs"))
            .expect("failed to read main.rs");
        let prod = main_rs.split("#[cfg(test)]\nmod tests").next().unwrap_or("");
        assert!(prod.contains("fn main()"), "scanner truncated before fn main()!");
        assert!(prod.contains("RunEvent::Exit"), "RunEvent::Exit hook missing from main.rs!");
    }

    #[test]
    fn blocking_tauri_commands_remain_async() {
        let cmds = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/commands.rs"))
            .expect("failed to read commands.rs");
        for fn_name in [
            "get_snapshot",
            "save_config",
            "install_fan_helper",
            "uninstall_fan_helper",
            "set_launch_at_login",
            "unload_ollama",
            "clean_memory",
            "quit_single_app",
            "control_ollama",
            "get_ollama_tuning",
            "set_ollama_tuning",
            "restore_ollama_plist_backup",
            "copy_text",
            "quit_app",
        ] {
            let needle = format!("pub(crate) async fn {fn_name}(");
            assert!(
                cmds.contains(&needle),
                "blocking command `{fn_name}` must remain async to prevent macOS UI thread freezes"
            );
        }
    }

    #[test]
    fn snapshot_avoids_full_sysinfo_refresh_and_gpu_walk() {
        let sys_rs = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/system.rs"))
            .expect("failed to read system.rs");
        assert!(
            !sys_rs.contains(".refresh_all(") && !sys_rs.contains("System::new_all("),
            "system.rs must use targeted sysinfo refresh to avoid 5s macOS IORegistry GPU walks"
        );
        let cargo_toml = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
            .expect("failed to read Cargo.toml");
        assert!(
            cargo_toml.contains("default-features = false") && !cargo_toml.contains("\"gpu\""),
            "sysinfo must keep default-features = false and exclude the unused `gpu` feature"
        );
    }

    #[test]
    fn frontend_avoids_global_mutation_observer_and_dyn_style() {
        let app_js = fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../frontend/app.js"),
        )
        .expect("failed to read app.js");
        assert!(
            !app_js.contains("MutationObserver") && !app_js.contains("data-dyn-style"),
            "app.js should use static CSS classes instead of a document-wide MutationObserver"
        );
    }

    #[test]
    fn install_fan_helper_enforces_4750_and_signature_verification() {
        let cmds = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/commands.rs"))
            .expect("failed to read commands.rs");
        for line in cmds.lines() {
            let code = line.split("//").next().unwrap_or("");
            assert!(
                !code.contains("4755"),
                "commands.rs must not install world-executable 4755 helper: {}",
                line.trim()
            );
        }
        assert!(
            cmds.contains("root:staff") && cmds.contains("4750"),
            "commands.rs must restrict fan helper to root:staff with mode 4750"
        );
        assert!(
            cmds.contains("/usr/bin/codesign") && cmds.contains("--verify") && cmds.contains("--strict"),
            "commands.rs must run strict codesign verification on bundled helper before elevation"
        );
        assert!(
            cmds.contains("is_symlink()"),
            "commands.rs must reject symlinked helper candidates"
        );

        let index_html = fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../frontend/index.html"),
        )
        .expect("failed to read index.html");
        assert!(
            index_html.contains("id=\"fanRiskAck\"")
                && !index_html.contains("id=\"fanRiskAck\" checked"),
            "fan helper install modal must require explicit unchecked risk acknowledgment"
        );
        assert!(
            index_html.contains("id=\"btnAllowHelper\" disabled"),
            "fan helper install button must be disabled until risk checkbox is checked"
        );
    }

    #[test]
    fn build_script_uses_hardened_runtime_notarization_and_no_deep_flag() {
        let script = fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../build-exis.sh"),
        )
        .expect("failed to read build-exis.sh");
        for line in script.lines() {
            let code = line.split('#').next().unwrap_or("");
            assert!(
                !code.contains("--deep"),
                "build-exis.sh must not use deprecated --deep codesign flag: {}",
                line.trim()
            );
        }
        assert!(script.contains("--options runtime"), "missing hardened runtime flag");
        assert!(script.contains("notarytool submit"), "missing notarytool submission");
        assert!(script.contains("stapler staple"), "missing stapler staple");
        assert!(script.contains("Entitlements.plist"), "missing explicit entitlements");

        let copy_res_idx = script
            .find("Contents/Resources/THIRD_PARTY_LICENSES.md")
            .expect("build-exis.sh must copy THIRD_PARTY_LICENSES.md into Contents/Resources");
        let copy_lic_idx = script
            .find("Contents/Resources/LICENSE")
            .expect("build-exis.sh must copy LICENSE into Contents/Resources");
        let sign_idx = script
            .find("sign_bundle_inside_out \"$BUNDLE_APP\"")
            .expect("build-exis.sh must sign bundle inside-out");
        assert!(
            copy_lic_idx < sign_idx && copy_res_idx < sign_idx,
            "LICENSE and THIRD_PARTY_LICENSES.md must be copied into EXIS.app BEFORE code signing"
        );
        assert!(
            script.contains("\"$STAGE_DIR/LICENSE\"")
                && script.contains("\"$STAGE_DIR/THIRD_PARTY_LICENSES.md\""),
            "LICENSE and THIRD_PARTY_LICENSES.md must also be copied into DMG staging directory"
        );
    }

    #[test]
    fn tray_clean_opens_confirmation_modal_with_unchecked_defaults() {
        let main_rs = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs"))
            .expect("failed to read main.rs");
        let prod = main_rs.split("#[cfg(test)]\nmod tests").next().unwrap_or("");
        assert!(
            prod.contains("\"open-clean-modal\""),
            "tray clean action must emit open-clean-modal for explicit user confirmation"
        );
        assert!(
            !prod.contains("clean_memory_impl("),
            "tray menu must never call clean_memory_impl without user confirmation"
        );
        let app_js = fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../frontend/app.js"),
        )
        .expect("failed to read app.js");
        assert!(
            !app_js.contains("class=\"clean-app-chk\" value=\"${esc(a.name)}\" checked"),
            "clean memory modal must not pre-select any application by default"
        );
        let index_html = fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../frontend/index.html"),
        )
        .expect("failed to read index.html");
        assert!(
            !index_html.contains("id=\"cleanUnloadModels\" checked"),
            "cleanUnloadModels must not be checked by default"
        );
    }

    #[test]
    fn clean_memory_only_reports_apps_verified_as_exited() {
        let attempted = vec![
            "Safari".to_string(),
            "Visual Studio Code".to_string(),
            "Slack".to_string(),
        ];
        let mut still_running = std::collections::HashSet::new();
        still_running.insert("Visual Studio Code".to_string()); // e.g., user cancelled unsaved prompt
        let closed = verified_closed_apps(&attempted, &still_running);
        assert_eq!(closed, vec!["Safari".to_string(), "Slack".to_string()]);
    }

    #[test]
    fn system_process_uses_exact_match_without_hiding_user_apps() {
        assert!(is_system_process("Dock"));
        assert!(is_system_process("bird"));
        assert!(is_system_process("Finder"));
        assert!(is_system_process("WindowServer"));
        assert!(is_system_process("com.apple.WebKit.WebContent"));
        assert!(is_system_process("mdworker_shared"));
        assert!(!is_system_process("Docker"));
        assert!(!is_system_process("Docker Desktop"));
        assert!(!is_system_process("Birdfont"));
        assert!(!is_system_process("dockutil"));
        assert!(!is_system_process("mds-client"));
        assert!(!is_system_process("Google Chrome"));
    }

    #[test]
    fn electron_processes_map_by_bundle_id_not_blindly_to_vscode() {
        assert_eq!(
            group_app_name_with_bundle("Electron", Some("com.microsoft.VSCode"), Some("Code")),
            "Visual Studio Code"
        );
        assert_eq!(
            group_app_name_with_bundle("Electron", Some("md.obsidian"), Some("Obsidian")),
            "Obsidian"
        );
        assert_eq!(
            group_app_name_with_bundle("Electron", None, None),
            "Electron"
        );
        assert!(!is_safely_closable_app("Electron"));

        let nested = Path::new("/Applications/Visual Studio Code.app/Contents/Frameworks/Code Helper (Renderer).app/Contents/MacOS/Code Helper (Renderer)");
        assert_eq!(
            outermost_app_bundle(nested),
            Some(PathBuf::from("/Applications/Visual Studio Code.app"))
        );

        let plist = "<dict><key>CFBundleIdentifier</key><string>com.microsoft.VSCode</string><key>CFBundleDisplayName</key><string>Visual Studio Code</string></dict>";
        assert_eq!(
            extract_plist_string_value(plist, "CFBundleIdentifier").as_deref(),
            Some("com.microsoft.VSCode")
        );
    }

    #[test]
    fn auto_all_runs_only_on_state_transition_or_safety_recovery() {
        let mut st = ThermalGuardState::default();
        // Startup: must verify macOS Automatic once
        assert!(should_run_auto_all(&st, false));
        // Steady-state verified Auto: skip redundant 1Hz root helper spawns
        st.applied_auto_verified = true;
        assert!(!should_run_auto_all(&st, false));
        // Safety recovery (e.g. sensor fault) ALWAYS re-verifies fail-closed Auto
        assert!(should_run_auto_all(&st, true));
        // Returning from manual SetFans clears verified flag -> must run AutoAll
        st.applied_auto_verified = false;
        assert!(should_run_auto_all(&st, false));
    }

    #[test]
    fn system_locale_detection_handles_tr_en_and_macos_apple_languages() {
        assert_eq!(config::detect_system_lang_from_str("tr_TR.UTF-8"), Some("tr"));
        assert_eq!(config::detect_system_lang_from_str("en_US.UTF-8"), Some("en"));
        assert_eq!(config::detect_system_lang_from_str("de_DE.UTF-8"), Some("en"));
        assert_eq!(config::detect_system_lang_from_str("C"), None);
        assert_eq!(
            config::detect_system_lang_from_str("(\n    \"tr-TR\",\n    \"en-US\"\n)"),
            Some("tr")
        );
        assert_eq!(
            config::detect_system_lang_from_str("(\n    \"en-US\",\n    \"tr-TR\"\n)"),
            Some("en")
        );
    }

    #[test]
    fn fan_helper_arg_allowlist_and_uninstall_auto_restore() {
        // Explicit allowlist for run_fan_helper
        assert!(is_fan_helper_arg_allowed(&["auto-all"]));
        assert!(is_fan_helper_arg_allowed(&["auto", "0"]));
        assert!(is_fan_helper_arg_allowed(&["auto", "3"]));
        assert!(is_fan_helper_arg_allowed(&["set", "0", "800"]));
        assert!(is_fan_helper_arg_allowed(&["set", "3", "10000"]));

        // Out-of-bounds, watchdog, and arbitrary arguments must be rejected fail-closed
        assert!(!is_fan_helper_arg_allowed(&["auto", "4"]));
        assert!(!is_fan_helper_arg_allowed(&["set", "4", "2000"]));
        assert!(!is_fan_helper_arg_allowed(&["set", "0", "799"]));
        assert!(!is_fan_helper_arg_allowed(&["set", "0", "10001"]));
        assert!(!is_fan_helper_arg_allowed(&["set", "0", "abc"]));
        assert!(!is_fan_helper_arg_allowed(&["watch", "1234", "10000"]));
        assert!(!is_fan_helper_arg_allowed(&["--help"]));
        assert!(!is_fan_helper_arg_allowed(&[]));

        // Runtime gate rejects disallowed args before ever touching the helper
        assert!(!run_fan_helper(&["watch", "1234", "10000"]));
        assert!(!run_fan_helper(&["set", "0", "100"]));
        assert!(!run_fan_helper(&[]));

        // Uninstall path must preserve restoring fans to macOS Automatic first
        let cmds_rs = fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("src/commands.rs"),
        )
        .expect("failed to read commands.rs");
        assert!(
            cmds_rs.contains("is_fan_helper_ready() && !apply_fan_auto_all()"),
            "uninstall_fan_helper_impl must restore fans to Automatic before removal"
        );
    }

    #[test]
    fn ollama_plist_backup_preserves_original_and_restores_cleanly() {
        let dir = std::env::temp_dir().join(format!("exis-plist-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp test dir");
        let plist = dir.join("com.example.ollama.plist");
        let original = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>Label</key><string>com.example.ollama</string></dict></plist>\n";
        let modified = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>Label</key><string>com.example.ollama</string><key>Edited</key><true/></dict></plist>\n";
        fs::write(&plist, original).expect("write original plist");

        // First backup creates .exis-backup with exact original content
        let backup = backup_ollama_plist_if_missing(&plist).expect("backup should succeed");
        assert_eq!(fs::read_to_string(&backup).expect("read backup"), original);

        // Mutating plist and calling backup again must NOT overwrite the pristine backup
        fs::write(&plist, modified).expect("write modified plist");
        let backup2 = backup_ollama_plist_if_missing(&plist).expect("second backup keeps original");
        assert_eq!(backup, backup2);
        assert_eq!(fs::read_to_string(&backup).expect("read backup2"), original);

        // Restoring brings back exact original content and clears the backup file
        restore_ollama_plist_from_backup(&plist).expect("restore should succeed");
        assert_eq!(fs::read_to_string(&plist).expect("read restored"), original);
        assert!(!backup.exists(), "backup file should be removed after successful restore");

        // Symlink target must be rejected fail-closed
        #[cfg(unix)]
        {
            let link = dir.join("symlink.plist");
            std::os::unix::fs::symlink(&plist, &link).expect("create symlink");
            assert!(backup_ollama_plist_if_missing(&link).is_err());
        }

        let _ = fs::remove_dir_all(&dir);
    }
}
