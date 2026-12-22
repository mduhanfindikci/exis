use super::*;

// ==================== TAURI COMMANDS ====================

#[tauri::command]
pub(crate) async fn get_snapshot(state: State<'_, AppState>) -> Result<SystemSnapshot, String> {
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
    tauri::async_runtime::spawn_blocking(move || collect_snapshot(&cfg, safe, boost, t_state))
        .await
        .map_err(|e| format!("Telemetri görevi başarısız: {e}"))
}

#[tauri::command]
pub(crate) fn get_config(state: State<AppState>) -> AppConfig {
    state.config.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[tauri::command]
pub(crate) async fn save_config(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    mut new_cfg: AppConfig,
) -> Result<(), String> {
    sanitize_config(&mut new_cfg);
    let cfg_to_save = new_cfg.clone();
    tauri::async_runtime::spawn_blocking(move || cfg_to_save.save())
        .await
        .map_err(|e| format!("Yapılandırma kayıt görevi başarısız: {e}"))??;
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
pub(crate) async fn install_fan_helper() -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(install_fan_helper_impl)
        .await
        .map_err(|e| format!("Fan yardımcı kurulum görevi başarısız: {e}"))?
}

fn install_fan_helper_impl() -> Result<bool, String> {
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
        "/bin/mkdir -p '{d}' && /usr/sbin/chown root:wheel '{d}' && /bin/chmod 755 '{d}' && /bin/rm -f '{t}' && /bin/cp '{s}' '{t}' && /usr/sbin/chown root:wheel '{t}' && /bin/chmod 4755 '{t}' && /bin/mv -f '{t}' '{h}'",
        d = dst_dir,
        t = tmp_path,
        s = src_sh,
        h = HELPER_INSTALL_PATH
    );
    let apple_script = format!(
        "do shell script \"{}\" with administrator privileges",
        shell_cmd.replace('\\', "\\\\").replace('"', "\\\"")
    );

    let out = Command::new("/usr/bin/osascript")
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
pub(crate) async fn uninstall_fan_helper() -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(uninstall_fan_helper_impl)
        .await
        .map_err(|e| format!("Fan yardımcı kaldırma görevi başarısız: {e}"))?
}

fn uninstall_fan_helper_impl() -> Result<bool, String> {
    if is_fan_helper_ready() && !apply_fan_auto_all() {
        return Err(
            "Tüm fanların macOS Otomatik moduna döndüğü doğrulanamadı. Güvenlik için watchdog ve exis-fan-helper korunuyor."
                .into(),
        );
    }
    stop_fan_watchdog();
    let shell_cmd = format!("/bin/rm -f '{}' && /bin/rmdir '/Library/Application Support/EXIS' 2>/dev/null || true", HELPER_INSTALL_PATH);
    let apple_script = format!(
        "do shell script \"{}\" with administrator privileges",
        shell_cmd.replace('"', "\\\"")
    );
    let out = Command::new("/usr/bin/osascript").args(["-e", &apple_script]).output().map_err(|e| e.to_string())?;
    Ok(out.status.success())
}

#[tauri::command]
pub(crate) async fn set_launch_at_login(enable: bool) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        set_launch_at_login_impl(enable);
        is_launch_at_login()
    })
    .await
    .map_err(|e| format!("Oturum başlangıç ayarı başarısız: {e}"))
}

#[tauri::command]
pub(crate) async fn unload_ollama() -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(unload_ollama_impl)
        .await
        .map_err(|e| format!("Ollama model boşaltma başarısız: {e}"))
}

#[tauri::command]
pub(crate) async fn clean_memory(
    apps: Vec<String>,
    unload_models: bool,
) -> Result<CleanResult, String> {
    tauri::async_runtime::spawn_blocking(move || clean_memory_impl(apps, unload_models))
        .await
        .map_err(|e| format!("Bellek temizleme görevi başarısız: {e}"))
}

#[tauri::command]
pub(crate) async fn quit_single_app(app_name: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(canonical) = canonical_closable_app(&app_name) {
            quit_gui_app(canonical);
            thread::sleep(Duration::from_millis(1200));
        }
    })
    .await
    .map_err(|e| format!("Uygulama kapatma görevi başarısız: {e}"))
}

pub(crate) fn current_uid() -> String {
    static UID_CACHE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    UID_CACHE
        .get_or_init(|| {
            Command::new("/usr/bin/id")
                .arg("-u")
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "501".into())
        })
        .clone()
}

pub(crate) fn find_ollama_launch_agent() -> Option<(String, PathBuf)> {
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

pub(crate) fn read_plist_env(plist: &Path, key: &str) -> String {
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

pub(crate) fn write_plist_env(plist: &Path, key: &str, val: &str) {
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
pub(crate) async fn control_ollama(action: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || control_ollama_impl(&action))
        .await
        .map_err(|e| format!("Ollama kontrol görevi başarısız: {e}"))
}

fn control_ollama_impl(action: &str) {
    if let Some((label, plist)) = find_ollama_launch_agent() {
        let domain = format!("gui/{}", current_uid());
        let target = format!("{}/{}", domain, label);
        let plist_str = plist.to_string_lossy().to_string();
        match action {
            "start" => {
                let _ = Command::new("/bin/launchctl").args(["bootstrap", &domain, &plist_str]).output();
                let _ = Command::new("/bin/launchctl").args(["kickstart", &target]).output();
            }
            "stop" => {
                let _ = Command::new("/bin/launchctl").args(["bootout", &domain, &plist_str]).output();
                let _ = Command::new("/usr/bin/osascript").args(["-e", "tell application \"Ollama\" to quit"]).output();
                let _ = Command::new("/usr/bin/pkill").args(["-x", "ollama"]).output();
            }
            "restart" => {
                let _ = Command::new("/bin/launchctl").args(["bootout", &domain, &plist_str]).output();
                let _ = Command::new("/usr/bin/osascript").args(["-e", "tell application \"Ollama\" to quit"]).output();
                let _ = Command::new("/usr/bin/pkill").args(["-x", "ollama"]).output();
                thread::sleep(Duration::from_millis(800));
                let _ = Command::new("/bin/launchctl").args(["bootstrap", &domain, &plist_str]).output();
            }
            _ => {}
        }
        return;
    }

    match action {
        "start" => {
            thread::spawn(|| {
                let _ = Command::new("/usr/bin/open").args(["-a", "Ollama"]).status();
            });
        }
        "stop" => {
            thread::spawn(|| {
                let _ = Command::new("/usr/bin/osascript").args(["-e", "tell application \"Ollama\" to quit"]).status();
                let _ = Command::new("/usr/bin/pkill").args(["-x", "ollama"]).status();
            });
        }
        "restart" => {
            let _ = Command::new("/usr/bin/osascript").args(["-e", "tell application \"Ollama\" to quit"]).output();
            let _ = Command::new("/usr/bin/pkill").args(["-x", "ollama"]).output();
            thread::sleep(Duration::from_millis(1000));
            thread::spawn(|| {
                let _ = Command::new("/usr/bin/open").args(["-a", "Ollama"]).status();
            });
        }
        _ => {}
    }
}

#[tauri::command]
pub(crate) async fn get_ollama_tuning() -> Result<OllamaTuning, String> {
    tauri::async_runtime::spawn_blocking(get_ollama_tuning_impl)
        .await
        .map_err(|e| format!("Ollama ayarları okunamadı: {e}"))
}

fn get_ollama_tuning_impl() -> OllamaTuning {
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

pub(crate) fn sanitize_ollama_tuning(tuning: &OllamaTuning) -> OllamaTuning {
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
pub(crate) async fn set_ollama_tuning(
    tuning: OllamaTuning,
    restart_ollama: bool,
) -> Result<OllamaTuning, String> {
    tauri::async_runtime::spawn_blocking(move || {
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
            let _ = Command::new("/bin/launchctl").args(["setenv", k, v]).output();
        }
        if let Some((_, plist)) = find_ollama_launch_agent() {
            for (k, v) in pairs {
                write_plist_env(&plist, k, v);
            }
        }
        if restart_ollama {
            control_ollama_impl("restart");
        }
        get_ollama_tuning_impl()
    })
    .await
    .map_err(|e| format!("Ollama ayarları kaydedilemedi: {e}"))
}

#[tauri::command]
pub(crate) async fn copy_text(text: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        if let Ok(mut child) = Command::new("/usr/bin/pbcopy").stdin(Stdio::piped()).spawn() {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            let _ = child.wait();
        }
    })
    .await
    .map_err(|e| format!("Pano kopyalama başarısız: {e}"))
}

#[tauri::command]
pub(crate) fn open_activity_monitor() {
    thread::spawn(|| {
        let _ = Command::new("/usr/bin/open").args(["-a", "Activity Monitor"]).status();
    });
}

#[tauri::command]
pub(crate) fn hide_window(app: tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
}

#[tauri::command]
pub(crate) async fn quit_app(app: tauri::AppHandle) {
    let _ = tauri::async_runtime::spawn_blocking(apply_fan_auto_all).await;
    app.exit(0);
}
