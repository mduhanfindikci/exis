#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod gpu;
use config::{sanitize_config, AppConfig};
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
use gpu::read_apple_gpu_telemetry;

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

use exis_macos::HELPER_INSTALL_PATH;

struct AppState {
    config: Mutex<AppConfig>,
    telemetry_history: Arc<Mutex<exis_core::TelemetryRingBuffer>>,
    safety_override: AtomicBool,
    ai_boost_active: AtomicBool,
    thermal_phase: AtomicU8,
}

fn select_cpu_temp_c(sensors: &[exis_core::TempSensorReading]) -> Option<f64> {
    sensors
        .iter()
        .find(|s| s.name == "CPU Core Average")
        .and_then(|s| s.temp_c.copied_value())
        .or_else(|| {
            sensors
                .iter()
                .find(|s| s.category == "CPU")
                .and_then(|s| s.temp_c.copied_value())
        })
        .or_else(|| sensors.first().and_then(|s| s.temp_c.copied_value()))
}

// ==================== MAIN ====================

fn main() {
    let initial_cfg = AppConfig::load();

    tauri::Builder::default()
        .manage(AppState {
            config: Mutex::new(initial_cfg.clone()),
            telemetry_history: Arc::new(Mutex::new(exis_core::TelemetryRingBuffer::new(60))),
            safety_override: AtomicBool::new(false),
            ai_boost_active: AtomicBool::new(false),
            thermal_phase: AtomicU8::new(ThermalPhase::Normal.to_u8()),
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            get_config,
            get_app_version,
            save_config,
            install_fan_helper,
            restore_legacy_fan_auto,
            uninstall_fan_helper,
            set_launch_at_login,
            unload_ollama,
            clean_memory,
            quit_single_app,
            control_ollama,
            get_ollama_tuning,
            set_ollama_tuning,
            restore_ollama_plist_backup,
            get_unified_models,
            inspect_model_metadata,
            plan_model_delete,
            apply_model_delete,
            unload_provider_model,
            reveal_model_in_finder,
            diagnose_model_fit,
            estimate_local_savings,
            list_optimization_profiles,
            run_model_benchmark,
            preview_ollama_transaction,
            apply_ollama_transaction,
            list_transaction_journal,
            prune_transaction_history,
            undo_last_transaction,
            restore_transaction_point,
            restore_all_transactions,
            scan_storage_overview,
            scan_app_leftovers,
            trash_storage_paths,
            reveal_storage_path,
            list_launch_agents,
            toggle_launch_agent,
            render_exis_ui,
            plan_exis_uninstall,
            apply_exis_uninstall,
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
            let show_i = MenuItem::with_id(
                app,
                "show",
                if is_en {
                    "Show / Hide EXIS"
                } else {
                    "EXIS'i Göster / Gizle"
                },
                true,
                None::<&str>,
            )?;
            let sep1 = PredefinedMenuItem::separator(app)?;
            let storage_i = MenuItem::with_id(
                app,
                "storage_tab",
                if is_en {
                    "Cleanup & Storage..."
                } else {
                    "Temizlik ve Depolama..."
                },
                true,
                None::<&str>,
            )?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let clean_i = MenuItem::with_id(
                app,
                "clean",
                if is_en {
                    "Free Memory..."
                } else {
                    "Belleği Rahatlat..."
                },
                true,
                None::<&str>,
            )?;
            let unload_i = MenuItem::with_id(
                app,
                "unload",
                if is_en {
                    "Unload Running AI Models"
                } else {
                    "Açık Modelleri Kapat"
                },
                true,
                None::<&str>,
            )?;
            let sep3 = PredefinedMenuItem::separator(app)?;
            let prefs_i = MenuItem::with_id(
                app,
                "prefs",
                if is_en {
                    "System & Preferences..."
                } else {
                    "Sistem ve Ayarlar..."
                },
                true,
                None::<&str>,
            )?;
            let act_i = MenuItem::with_id(
                app,
                "activity",
                if is_en {
                    "Activity Monitor"
                } else {
                    "Etkinlik Monitörü"
                },
                true,
                None::<&str>,
            )?;
            let sep4 = PredefinedMenuItem::separator(app)?;
            let quit_i = MenuItem::with_id(
                app,
                "quit",
                if is_en { "Quit EXIS" } else { "EXIS'i Kapat" },
                true,
                None::<&str>,
            )?;

            let tray_menu = Menu::with_items(
                app,
                &[
                    &show_i, &sep1, &storage_i, &sep2, &clean_i, &unload_i, &sep3, &prefs_i,
                    &act_i, &sep4, &quit_i,
                ],
            )?;

            let tray_img =
                tauri::image::Image::new(include_bytes!("../icons/tray-template.rgba"), 36, 36);
            let _tray = TrayIconBuilder::with_id("main-tray")
                .icon_templated(tray_img)
                .title("")
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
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
                    "storage_tab" => {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                            let _ = win.emit("open-tab", "storage");
                        }
                    }
                    "clean" => {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                            let _ = win.emit("open-clean-modal", ());
                        }
                    }
                    "unload" => {
                        thread::spawn(|| {
                            let _ = unload_ollama_impl();
                        });
                    }
                    "prefs" => {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                            let _ = win.emit("open-tab", "system");
                        }
                    }
                    "activity" => {
                        open_activity_monitor();
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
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

            // Independent Read-Only Hardware Telemetry Poller (1s monotonic)
            // Fan writes remain strictly disabled until signed SMAppService + XPC ships.
            thread::spawn(move || {
                let interval = Duration::from_secs(1);
                loop {
                    let tick_start = Instant::now();
                    let _ = mac_hw::refresh_and_cache_hw();
                    let remaining = interval.saturating_sub(tick_start.elapsed());
                    thread::sleep(if remaining.is_zero() {
                        Duration::from_millis(50)
                    } else {
                        remaining
                    });
                }
            });

            // Background System / AI Telemetry & Menu Bar Tray Updater
            // Uses the exact same single-source RAM function (`exis_macos::read_system_memory`) as Cockpit & Clean Memory.
            let handle = app.handle().clone();
            thread::spawn(move || {
                let mut last_title: Option<String> = None;
                loop {
                    let cfg = handle
                        .state::<AppState>()
                        .config
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .clone();
                    let ram_pct = exis_macos::read_system_memory().value().map(|m| m.used_pct);

                    let (loaded_count, lm_active, _) = if cfg.bar_show_ai {
                        probe_active_ai_summary()
                    } else {
                        (0, false, false)
                    };

                    // Reuse <2s fresh hardware reading from the 1s hardware thread (zero extra SMC/IOHID IPC)
                    let hw = mac_hw::read_cached_hw_or_live(Duration::from_secs(2));
                    let cpu_temp = select_cpu_temp_c(&hw.sensors);
                    // Reuse 5s cached Apple Silicon GPU telemetry (returns None when unavailable, never fake 0)
                    let gpu_pct = read_apple_gpu_telemetry().utilization_pct.map(f64::from);

                    {
                        let state = handle.state::<AppState>();
                        let mut hist = state
                            .telemetry_history
                            .lock()
                            .unwrap_or_else(|e| e.into_inner());
                        hist.push(ram_pct, gpu_pct, cpu_temp);
                    }

                    let title = format_tray_title(
                        &cfg,
                        ram_pct,
                        cpu_temp,
                        None,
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
                        // Read-only mode never writes manual fan speeds; never invoke legacy setuid helper unprompted on exit.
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
        assert!(!is_valid_ai_health_body(
            8080,
            "<html><body>Nginx</body></html>"
        ));
        assert!(is_valid_ai_health_body(
            8000,
            r#"{"object":"list","data":[]}"#
        ));
        assert!(!is_valid_ai_health_body(8000, "Directory listing for /"));
        assert!(is_valid_ai_health_body(
            8188,
            r#"{"system":{"os":"posix"},"devices":[]}"#
        ));
        assert!(!is_valid_ai_health_body(8188, "404 Not Found"));
    }

    #[test]
    fn launchctl_disabled_parser_detects_disabled_login_item() {
        let sample = r#"disabled services = {
    "com.mduhanfindikci.exis" => disabled
    "com.other.app" => enabled
}"#;
        assert!(is_service_disabled_in_launchctl(
            sample,
            "com.mduhanfindikci.exis"
        ));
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
        assert_eq!(
            canonical_closable_app("google chrome"),
            Some("Google Chrome")
        );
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
        assert_eq!(
            evaluate_thermal_guard(&mut st, true, "soft", 86.0, 1500, 1000, 4900),
            None
        );
        assert_eq!(
            evaluate_thermal_guard(&mut st, true, "soft", 90.0, 1500, 1000, 4900),
            None
        );
        assert_eq!(st.phase, ThermalPhase::Normal);
    }

    #[test]
    fn thermal_guard_ramps_gradually_and_holds_2000_rpm_floor() {
        let mut st = ThermalGuardState::default();
        // 95C triggers soft ramp starting at 2000 RPM (not 4900!)
        assert_eq!(
            evaluate_thermal_guard(&mut st, true, "soft", 95.0, 1500, 1000, 4900),
            Some(2000)
        );
        assert_eq!(st.phase, ThermalPhase::Ramping);
        // Still hot -> steps +300 RPM
        assert_eq!(
            evaluate_thermal_guard(&mut st, true, "soft", 95.5, 2000, 1000, 4900),
            Some(2300)
        );
        assert_eq!(
            evaluate_thermal_guard(&mut st, true, "soft", 93.5, 2300, 1000, 4900),
            Some(2600)
        );
        // Cooling between 86C and 93C -> holds 2600 RPM without overshooting
        assert_eq!(
            evaluate_thermal_guard(&mut st, true, "soft", 90.0, 2600, 1000, 4900),
            Some(2600)
        );
        // Reaches cool target (86C) -> settles into 2000 RPM equilibrium floor
        assert_eq!(
            evaluate_thermal_guard(&mut st, true, "soft", 86.0, 2600, 1000, 4900),
            Some(2000)
        );
        assert_eq!(st.phase, ThermalPhase::HoldingFloor);
        // Stays on 2000 RPM floor while load continues around 78C
        assert_eq!(
            evaluate_thermal_guard(&mut st, true, "soft", 78.0, 2000, 1000, 4900),
            Some(2000)
        );
        // Drops to 70C -> workload done, returns to user profile
        assert_eq!(
            evaluate_thermal_guard(&mut st, true, "soft", 70.0, 2000, 1000, 4900),
            None
        );
        assert_eq!(st.phase, ThermalPhase::Normal);
    }

    #[test]
    fn thermal_guard_enforces_100c_emergency_with_hysteresis() {
        let mut st = ThermalGuardState::default();
        assert_eq!(
            evaluate_thermal_guard(&mut st, true, "late", 100.0, 1800, 1000, 4900),
            Some(4900)
        );
        assert_eq!(st.phase, ThermalPhase::Emergency);
        // Hysteresis keeps emergency above 95C
        assert_eq!(
            evaluate_thermal_guard(&mut st, true, "late", 96.0, 4900, 1000, 4900),
            Some(4900)
        );
        // Below 95C transitions smoothly to ramping down
        assert_eq!(
            evaluate_thermal_guard(&mut st, true, "late", 94.0, 4900, 1000, 4900),
            Some(4600)
        );
        assert_eq!(st.phase, ThermalPhase::Ramping);
        // At 88C (late cool target) settles to 2000 RPM floor
        assert_eq!(
            evaluate_thermal_guard(&mut st, true, "late", 88.0, 4600, 1000, 4900),
            Some(2000)
        );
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
        assert_eq!(
            evaluate_thermal_guard(&mut st, false, "soft", 96.0, 1500, 1000, 4900),
            None
        );
        assert_eq!(st.phase, ThermalPhase::Normal);
        // Mandatory 100C hard emergency still engages
        assert_eq!(
            evaluate_thermal_guard(&mut st, false, "soft", 100.0, 1500, 1000, 4900),
            Some(4900)
        );
        assert_eq!(st.phase, ThermalPhase::Emergency);
        // Below 95C returns cleanly to Normal without holding floor
        assert_eq!(
            evaluate_thermal_guard(&mut st, false, "soft", 94.0, 4900, 1000, 4900),
            None
        );
        assert_eq!(st.phase, ThermalPhase::Normal);
    }

    fn sample_fans_dual() -> Vec<FanInfo> {
        vec![
            FanInfo {
                name: "Fan 0".into(),
                current_rpm: 1500,
                min_rpm: 1000,
                max_rpm: 4900,
            },
            FanInfo {
                name: "Fan 1".into(),
                current_rpm: 1800,
                min_rpm: 1500,
                max_rpm: 6200,
            },
        ]
    }

    fn sample_sensor(name: &str, category: &str, temp_c: f64) -> TempSensor {
        TempSensor {
            name: name.into(),
            category: category.into(),
            icon: "cpu".into(),
            temp_c,
        }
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
        assert_eq!(
            recovered.action,
            FanAction::SetFans(vec![(0, 2400), (1, 2400)])
        );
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
                assert!(
                    targets[1].1 > 2000,
                    "Fan 1 should scale above Fan 0 absolute RPM"
                );
            }
            other => panic!("Expected SetFans, got {:?}", other),
        }
        assert_eq!(st.phase, ThermalPhase::Ramping);
    }

    fn collect_workspace_rust_files(workspace_root: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let mut stack = vec![
            workspace_root.join("app/src-tauri/src"),
            workspace_root.join("crates"),
        ];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    if p.file_name().and_then(|n| n.to_str()) != Some("target") {
                        stack.push(p);
                    }
                } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
                    out.push(p);
                }
            }
        }
        out.sort();
        out
    }

    #[test]
    fn production_commands_use_absolute_paths_only() {
        let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let files = collect_workspace_rust_files(&workspace_root);
        assert!(
            files.len() >= 25,
            "expected workspace Rust files to be scanned"
        );
        for path in files {
            let rel = path
                .strip_prefix(&workspace_root)
                .unwrap_or(&path)
                .display()
                .to_string();
            let content = fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("failed to read {}: {}", rel, e));
            let prod = content
                .split("#[cfg(test)]\nmod tests")
                .next()
                .unwrap_or("");
            let prod = prod
                .split("#[cfg(all(test, target_os = \"macos\"))]\nmod tests")
                .next()
                .unwrap_or("");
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
        let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let files = collect_workspace_rust_files(&workspace_root);
        assert!(
            files.len() >= 25,
            "expected workspace Rust files to be scanned"
        );
        for path in files {
            let rel = path
                .strip_prefix(&workspace_root)
                .unwrap_or(&path)
                .display()
                .to_string();
            let content = fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("failed to read {}: {}", rel, e));
            let prod = content
                .split("#[cfg(test)]\nmod tests")
                .next()
                .unwrap_or("");
            let prod = prod
                .split("#[cfg(all(test, target_os = \"macos\"))]\nmod tests")
                .next()
                .unwrap_or("");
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
    fn memory_comes_from_single_source_never_sysinfo_memory() {
        let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        for rel in ["main.rs", "system.rs", "commands.rs"] {
            let content = fs::read_to_string(src_dir.join(rel)).expect("read src");
            let prod = content
                .split("#[cfg(test)]\nmod tests")
                .next()
                .unwrap_or("");
            for (idx, line) in prod.lines().enumerate() {
                let code = line.split("//").next().unwrap_or("");
                assert!(
                    !code.contains("used_memory")
                        && !code.contains("available_memory")
                        && !code.contains("refresh_memory"),
                    "RAM must be read exclusively from exis_macos::read_system_memory() in {}:{}: {}",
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
        let prod = main_rs
            .split("#[cfg(test)]\nmod tests")
            .next()
            .unwrap_or("");
        assert!(
            prod.contains("fn main()"),
            "scanner truncated before fn main()!"
        );
        assert!(
            prod.contains("RunEvent::Exit"),
            "RunEvent::Exit hook missing from main.rs!"
        );
    }

    #[test]
    fn blocking_tauri_commands_remain_async() {
        let cmds =
            fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/commands.rs"))
                .expect("failed to read commands.rs");
        for fn_name in [
            "get_snapshot",
            "save_config",
            "install_fan_helper",
            "restore_legacy_fan_auto",
            "uninstall_fan_helper",
            "set_launch_at_login",
            "unload_ollama",
            "clean_memory",
            "quit_single_app",
            "control_ollama",
            "get_ollama_tuning",
            "set_ollama_tuning",
            "restore_ollama_plist_backup",
            "get_unified_models",
            "inspect_model_metadata",
            "plan_model_delete",
            "apply_model_delete",
            "unload_provider_model",
            "reveal_model_in_finder",
            "diagnose_model_fit",
            "run_model_benchmark",
            "preview_ollama_transaction",
            "apply_ollama_transaction",
            "list_transaction_journal",
            "prune_transaction_history",
            "undo_last_transaction",
            "restore_transaction_point",
            "restore_all_transactions",
            "scan_storage_overview",
            "scan_app_leftovers",
            "trash_storage_paths",
            "reveal_storage_path",
            "list_launch_agents",
            "toggle_launch_agent",
            "render_exis_ui",
            "plan_exis_uninstall",
            "apply_exis_uninstall",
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
        let sys_rs =
            fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/system.rs"))
                .expect("failed to read system.rs");
        assert!(
            !sys_rs.contains(".refresh_all(") && !sys_rs.contains("System::new_all("),
            "system.rs must use targeted sysinfo refresh to avoid 5s macOS IORegistry GPU walks"
        );
        let cargo_toml =
            fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
                .expect("failed to read Cargo.toml");
        assert!(
            cargo_toml.contains("default-features = false") && !cargo_toml.contains("\"gpu\""),
            "sysinfo must keep default-features = false and exclude the unused `gpu` feature"
        );
    }

    #[test]
    fn frontend_avoids_global_mutation_observer_and_dyn_style() {
        let app_js =
            fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../frontend/app.js"))
                .expect("failed to read app.js");
        assert!(
            !app_js.contains("MutationObserver") && !app_js.contains("data-dyn-style"),
            "app.js should use static CSS classes instead of a document-wide MutationObserver"
        );
    }

    #[test]
    fn install_fan_helper_is_disabled_fail_closed_across_all_layers() {
        let install_err = install_fan_helper_impl().expect_err("install must fail closed");
        assert_eq!(install_err.code, "FAN_HELPER_INSTALL_DISABLED");

        let uninstall_err = uninstall_fan_helper_impl(false)
            .expect_err("uninstall without explicit confirmation must fail closed");
        assert_eq!(uninstall_err.code, "UNINSTALL_CONFIRMATION_REQUIRED");

        let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        for rel in ["commands.rs", "thermal.rs", "main.rs"] {
            let content = fs::read_to_string(src_dir.join(rel)).expect("read src file");
            let prod = content
                .split("#[cfg(test)]\nmod tests")
                .next()
                .unwrap_or("");
            for (idx, line) in prod.lines().enumerate() {
                let code = line.split("//").next().unwrap_or("");
                assert!(
                    !code.contains("chmod 4")
                        && !code.contains("\"set\"")
                        && !code.contains("\"watch\""),
                    "forbidden legacy setuid install or set/watch write path in {}:{}: {}",
                    rel,
                    idx + 1,
                    line.trim()
                );
                if rel != "thermal.rs" {
                    assert!(
                        !code.contains("4750") && !code.contains("4755"),
                        "non-audit module must not reference setuid modes in {}:{}: {}",
                        rel,
                        idx + 1,
                        line.trim()
                    );
                }
            }
        }

        let app_js =
            fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../frontend/app.js"))
                .expect("failed to read app.js");
        assert!(
            !app_js.contains("invoke('install_fan_helper')"),
            "frontend must not invoke legacy install_fan_helper"
        );
        assert!(
            app_js.contains("invoke('restore_legacy_fan_auto')")
                && app_js.contains("invoke('uninstall_fan_helper', { confirmed: true })"),
            "frontend must expose only explicit Auto restore and confirmed legacy helper removal"
        );

        let build_sh =
            fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../build-exis.sh"))
                .expect("failed to read build-exis.sh");
        for line in build_sh.lines() {
            let code = line.split('#').next().unwrap_or("");
            assert!(
                !code.contains("exis-fan-helper"),
                "build-exis.sh must not bundle legacy exis-fan-helper into EXIS.app: {}",
                line.trim()
            );
        }
    }

    #[test]
    fn build_script_uses_hardened_runtime_notarization_and_no_deep_flag() {
        let script =
            fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../build-exis.sh"))
                .expect("failed to read build-exis.sh");
        for line in script.lines() {
            let code = line.split('#').next().unwrap_or("");
            assert!(
                !code.contains("--deep"),
                "build-exis.sh must not use deprecated --deep codesign flag: {}",
                line.trim()
            );
        }
        assert!(
            script.contains("--options runtime"),
            "missing hardened runtime flag"
        );
        assert!(
            script.contains("notarytool submit"),
            "missing notarytool submission"
        );
        assert!(script.contains("stapler staple"), "missing stapler staple");
        assert!(
            script.contains("Entitlements.plist"),
            "missing explicit entitlements"
        );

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
                && script.contains("\"$STAGE_DIR/THIRD_PARTY_LICENSES.md\"")
                && script.contains("\"$STAGE_DIR/PRIVACY.md\"")
                && script.contains("\"$STAGE_DIR/TERMS.md\""),
            "All 4 legal/license documents must be copied into DMG staging directory"
        );
        assert!(
            script.contains("Contents/Resources/PRIVACY.md")
                && script.contains("Contents/Resources/TERMS.md"),
            "PRIVACY.md and TERMS.md must be copied into EXIS.app BEFORE code signing"
        );
    }

    #[test]
    fn tauri_conf_csp_and_frontend_have_zero_unsafe_or_inline_code() {
        let tauri_conf =
            fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json"))
                .expect("read tauri.conf.json");
        assert!(
            !tauri_conf.contains("unsafe-inline") && !tauri_conf.contains("unsafe-eval"),
            "tauri.conf.json CSP must never contain unsafe-inline or unsafe-eval"
        );
        for rel in ["../frontend/index.html", "../frontend/app.js"] {
            let text = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(rel))
                .expect("read frontend file");
            assert!(
                !text.contains("onclick=")
                    && !text.contains("onchange=")
                    && !text.contains("style=\""),
                "strict CSP violation (inline handler or style attribute) in {rel}"
            );
        }
    }

    #[test]
    fn tray_clean_opens_confirmation_modal_with_unchecked_defaults() {
        let main_rs = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs"))
            .expect("failed to read main.rs");
        let prod = main_rs
            .split("#[cfg(test)]\nmod tests")
            .next()
            .unwrap_or("");
        assert!(
            prod.contains("\"open-clean-modal\""),
            "tray clean action must emit open-clean-modal for explicit user confirmation"
        );
        assert!(
            !prod.contains("clean_memory_impl("),
            "tray menu must never call clean_memory_impl without user confirmation"
        );
        let app_js =
            fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../frontend/app.js"))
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
        assert_eq!(
            config::detect_system_lang_from_str("tr_TR.UTF-8"),
            Some("tr")
        );
        assert_eq!(
            config::detect_system_lang_from_str("en_US.UTF-8"),
            Some("en")
        );
        assert_eq!(
            config::detect_system_lang_from_str("de_DE.UTF-8"),
            Some("en")
        );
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
    fn legacy_helper_audit_and_recovery_allowlist() {
        // Explicit recovery-only allowlist for run_fan_helper
        assert!(is_fan_helper_arg_allowed(&["auto-all"]));
        assert!(is_fan_helper_arg_allowed(&["auto", "0"]));
        assert!(is_fan_helper_arg_allowed(&["auto", "3"]));

        // ALL set, watch, out-of-bounds, and arbitrary arguments must fail closed
        assert!(!is_fan_helper_arg_allowed(&["auto", "4"]));
        assert!(!is_fan_helper_arg_allowed(&["set", "0", "800"]));
        assert!(!is_fan_helper_arg_allowed(&["set", "0", "2000"]));
        assert!(!is_fan_helper_arg_allowed(&["set", "3", "10000"]));
        assert!(!is_fan_helper_arg_allowed(&["watch", "1234", "10000"]));
        assert!(!is_fan_helper_arg_allowed(&["--help"]));
        assert!(!is_fan_helper_arg_allowed(&[]));

        // Runtime gate rejects set/watch before ever touching disk
        assert!(!run_fan_helper(&["set", "0", "2000"]));
        assert!(!run_fan_helper(&["watch", "1234", "10000"]));
        assert!(!run_fan_helper(&[]));

        // Permission & symlink classifier covers 4750, 4755, tampered symlinks, and unsafe perms
        assert_eq!(
            classify_legacy_helper_meta(false, true, Some(0), Some(0o4750), true),
            (true, true, "legacy_setuid_4750")
        );
        assert_eq!(
            classify_legacy_helper_meta(false, true, Some(0), Some(0o4755), true),
            (true, true, "legacy_setuid_4755")
        );
        assert_eq!(
            classify_legacy_helper_meta(false, true, Some(0), Some(0o4751), true),
            (true, true, "legacy_setuid_other")
        );
        assert_eq!(
            classify_legacy_helper_meta(true, false, Some(0), Some(0o4750), true),
            (false, false, "symlink_tampered")
        );
        assert_eq!(
            classify_legacy_helper_meta(false, true, Some(501), Some(0o4750), true),
            (true, false, "unsafe_permissions")
        );
        assert_eq!(
            classify_legacy_helper_meta(false, true, Some(0), Some(0o4777), true),
            (true, false, "unsafe_permissions")
        );
        assert_eq!(
            classify_legacy_helper_meta(false, true, Some(0), Some(0o4750), false),
            (true, false, "unsafe_permissions")
        );

        // Real filesystem audit on temp directory (missing, non-root file, symlink)
        let dir = std::env::temp_dir().join(format!("exis-audit-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp audit dir");
        let missing = dir.join("missing-helper");
        let missing_audit = audit_legacy_fan_helper_at(&missing);
        assert!(!missing_audit.present);
        assert_eq!(missing_audit.status_code, "none");

        let regular = dir.join("user-helper");
        fs::write(&regular, b"stub").expect("write stub");
        let regular_audit = audit_legacy_fan_helper_at(&regular);
        assert!(regular_audit.present);
        assert!(!regular_audit.is_symlink);
        assert!(!regular_audit.can_restore_auto);
        assert_eq!(regular_audit.status_code, "unsafe_permissions");

        #[cfg(unix)]
        {
            let link = dir.join("symlink-helper");
            std::os::unix::fs::symlink(&regular, &link).expect("create symlink");
            let link_audit = audit_legacy_fan_helper_at(&link);
            assert!(link_audit.present);
            assert!(link_audit.is_symlink);
            assert!(!link_audit.can_restore_auto);
            assert_eq!(link_audit.status_code, "symlink_tampered");
        }
        let _ = fs::remove_dir_all(&dir);

        // Uninstall path must still restore fans to Automatic before removing a safe legacy binary
        let cmds_rs =
            fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/commands.rs"))
                .expect("failed to read commands.rs");
        assert!(
            cmds_rs.contains("if !apply_fan_auto_all()"),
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
        assert!(
            !backup.exists(),
            "backup file should be removed after successful restore"
        );

        // Symlink target must be rejected fail-closed
        #[cfg(unix)]
        {
            let link = dir.join("symlink.plist");
            std::os::unix::fs::symlink(&plist, &link).expect("create symlink");
            assert!(backup_ollama_plist_if_missing(&link).is_err());
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn quit_gui_app_rejects_non_allowlisted_and_injection_payloads() {
        assert!(!quit_gui_app("Safari\" to do shell script \"id"));
        assert!(!quit_gui_app("Terminal"));
        assert!(!quit_gui_app("Finder"));
        assert!(!quit_gui_app(""));
        assert!(!quit_gui_app("Safari\nquit"));
    }

    #[test]
    fn background_telemetry_sample_prefers_cpu_sensor_and_records_all_three_series() {
        let sensors = vec![
            exis_core::TempSensorReading {
                name: "GPU Cluster Average".into(),
                category: "GPU".into(),
                icon: "gpu".into(),
                temp_c: exis_core::Metric::Value(41.0),
            },
            exis_core::TempSensorReading {
                name: "Performance Core 1".into(),
                category: "CPU".into(),
                icon: "cpu".into(),
                temp_c: exis_core::Metric::Value(52.4),
            },
        ];
        assert_eq!(select_cpu_temp_c(&sensors), Some(52.4));

        let with_avg = vec![
            sensors[0].clone(),
            sensors[1].clone(),
            exis_core::TempSensorReading {
                name: "CPU Core Average".into(),
                category: "CPU".into(),
                icon: "cpu".into(),
                temp_c: exis_core::Metric::Value(48.7),
            },
        ];
        assert_eq!(select_cpu_temp_c(&with_avg), Some(48.7));

        let mut rb = exis_core::TelemetryRingBuffer::new(60);
        let gpu = gpu::GpuTelemetry {
            utilization_pct: Some(37.5_f32),
            ..Default::default()
        };
        let gpu_pct = gpu.utilization_pct.map(f64::from);
        rb.push(Some(61.2), gpu_pct, select_cpu_temp_c(&with_avg));
        let snap = rb.snapshot();
        assert_eq!(snap.ram_pct, vec![61.2]);
        assert_eq!(snap.gpu_pct, vec![37.5]);
        assert_eq!(snap.cpu_temp_c, vec![48.7]);
    }
}
