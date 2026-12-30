use super::*;

// ==================== TAURI COMMANDS ====================

#[tauri::command]
pub(crate) async fn get_snapshot(
    state: State<'_, AppState>,
    force: Option<bool>,
) -> Result<SystemSnapshot, String> {
    let cfg = state
        .config
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let safe = state.safety_override.load(Ordering::Relaxed);
    let boost = state.ai_boost_active.load(Ordering::Relaxed);
    let t_state = ThermalPhase::from_u8(state.thermal_phase.load(Ordering::Relaxed))
        .as_str()
        .to_string();
    let force_refresh = force.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || {
        collect_snapshot_with_options(&cfg, safe, boost, t_state, force_refresh)
    })
    .await
    .map_err(|e| format!("Telemetri görevi başarısız: {e}"))
}

#[tauri::command]
pub(crate) fn get_config(state: State<AppState>) -> AppConfig {
    state
        .config
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

#[tauri::command]
pub(crate) fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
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
    let dock_changed = {
        let mut guard = state.config.lock().unwrap_or_else(|e| e.into_inner());
        let dock_changed = guard.show_dock_icon != new_cfg.show_dock_icon;
        *guard = new_cfg.clone();
        dock_changed
    };
    #[cfg(target_os = "macos")]
    if dock_changed {
        let policy = if new_cfg.show_dock_icon {
            tauri::ActivationPolicy::Regular
        } else {
            tauri::ActivationPolicy::Accessory
        };
        let _ = app.set_activation_policy(policy);
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn install_fan_helper() -> Result<bool, CommandError> {
    tauri::async_runtime::spawn_blocking(install_fan_helper_impl)
        .await
        .map_err(|e| {
            CommandError::new(
                "TASK_JOIN_ERROR",
                format!("Fan yardımcı kurulum görevi başarısız: {e}"),
            )
        })?
}

pub(crate) fn install_fan_helper_impl() -> Result<bool, CommandError> {
    Err(CommandError::new(
        "FAN_HELPER_INSTALL_DISABLED",
        "Güvenlik nedeniyle eski setuid fan yardımcısı kurulumu tüm katmanlarda kapatılmıştır. Fan yazma kontrolü yalnızca Apple Developer ID imzalı SMAppService + XPC mimarisiyle yeniden açılacaktır. Canlı sıcaklık ve fan izleme salt-okunur modda çalışır.",
    ))
}

#[tauri::command]
pub(crate) async fn restore_legacy_fan_auto() -> Result<LegacyAutoRestoreResult, CommandError> {
    tauri::async_runtime::spawn_blocking(restore_legacy_fan_auto_impl)
        .await
        .map_err(|e| {
            CommandError::new(
                "TASK_JOIN_ERROR",
                format!("Fan otomatiğe döndürme görevi başarısız: {e}"),
            )
        })?
}

pub(crate) fn restore_legacy_fan_auto_impl() -> Result<LegacyAutoRestoreResult, CommandError> {
    let audit = audit_legacy_fan_helper();
    if !audit.present {
        return Err(CommandError::new(
            "LEGACY_HELPER_NOT_FOUND",
            "Diskte kurulu eski fan yardımcısı bulunamadı.",
        ));
    }
    if !audit.can_restore_auto {
        return Err(CommandError::new(
            "LEGACY_HELPER_UNSAFE_REFUSED",
            format!(
                "Güvenlik ihlali: {} doğrulanamıyor (durum: {}). Otomatiğe döndürme güvenlik nedeniyle engellendi; dosyayı kaldırın.",
                audit.path, audit.status_code
            ),
        ));
    }
    if apply_fan_auto_all() {
        Ok(LegacyAutoRestoreResult {
            restored: true,
            path: audit.path,
        })
    } else {
        Err(CommandError::new(
            "LEGACY_AUTO_RESTORE_FAILED",
            "Fanların macOS Otomatik moduna döndüğü doğrulanamadı.",
        ))
    }
}

#[tauri::command]
pub(crate) async fn uninstall_fan_helper(
    confirmed: Option<bool>,
) -> Result<LegacyUninstallResult, CommandError> {
    let explicit_confirm = confirmed.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || uninstall_fan_helper_impl(explicit_confirm))
        .await
        .map_err(|e| {
            CommandError::new(
                "TASK_JOIN_ERROR",
                format!("Fan yardımcı kaldırma görevi başarısız: {e}"),
            )
        })?
}

pub(crate) fn uninstall_fan_helper_impl(
    confirmed: bool,
) -> Result<LegacyUninstallResult, CommandError> {
    if !confirmed {
        return Err(CommandError::new(
            "UNINSTALL_CONFIRMATION_REQUIRED",
            "Eski fan yardımcısını kaldırmak için açık kullanıcı onayı gereklidir.",
        ));
    }
    let audit = audit_legacy_fan_helper();
    if !audit.present {
        return Err(CommandError::new(
            "LEGACY_HELPER_NOT_FOUND",
            "Kaldırılacak eski fan yardımcısı bulunamadı.",
        ));
    }

    let restored_auto = if audit.can_restore_auto {
        if !apply_fan_auto_all() {
            return Err(CommandError::new(
                "LEGACY_AUTO_RESTORE_FAILED",
                "Tüm fanların macOS Otomatik moduna döndüğü doğrulanamadı. Kaldırma işlemi güvenlik nedeniyle durduruldu.",
            ));
        }
        true
    } else {
        // Never execute a symlinked or tampered file; remove only the verified literal path.
        false
    };

    let shell_cmd = format!(
        "/bin/rm -f '{}' && /bin/rmdir '/Library/Application Support/EXIS' 2>/dev/null || true",
        HELPER_INSTALL_PATH
    );
    let apple_script = format!(
        "do shell script \"{}\" with administrator privileges",
        shell_cmd.replace('"', "\\\"")
    );
    let out = Command::new("/usr/bin/osascript")
        .args(["-e", &apple_script])
        .output()
        .map_err(|e| CommandError::new("OSASCRIPT_FAILED", e.to_string()))?;

    if out.status.success() && !audit_legacy_fan_helper().present {
        Ok(LegacyUninstallResult {
            removed: true,
            restored_auto,
            path: HELPER_INSTALL_PATH.into(),
        })
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(CommandError::new(
            "LEGACY_UNINSTALL_FAILED",
            if err.is_empty() {
                "Yönetici izni iptal edildi veya dosya kaldırılamadı.".into()
            } else {
                err
            },
        ))
    }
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
    tauri::async_runtime::spawn_blocking(|| {
        let n = unload_ollama_impl();
        invalidate_installed_models_cache();
        n
    })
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
        let fname = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_lowercase();
        if !fname.contains("ollama") || fname.contains("localai-guard") || fname.contains("exis") {
            continue;
        }
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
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
    tauri::async_runtime::spawn_blocking(move || {
        control_ollama_impl(&action);
        invalidate_installed_models_cache();
    })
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
                let _ = Command::new("/bin/launchctl")
                    .args(["bootstrap", &domain, &plist_str])
                    .output();
                let _ = Command::new("/bin/launchctl")
                    .args(["kickstart", &target])
                    .output();
            }
            "stop" => {
                let _ = Command::new("/bin/launchctl")
                    .args(["bootout", &domain, &plist_str])
                    .output();
                let _ = Command::new("/usr/bin/osascript")
                    .args(["-e", "tell application \"Ollama\" to quit"])
                    .output();
                let _ = Command::new("/usr/bin/pkill")
                    .args(["-x", "ollama"])
                    .output();
            }
            "restart" => {
                let _ = Command::new("/bin/launchctl")
                    .args(["bootout", &domain, &plist_str])
                    .output();
                let _ = Command::new("/usr/bin/osascript")
                    .args(["-e", "tell application \"Ollama\" to quit"])
                    .output();
                let _ = Command::new("/usr/bin/pkill")
                    .args(["-x", "ollama"])
                    .output();
                thread::sleep(Duration::from_millis(800));
                let _ = Command::new("/bin/launchctl")
                    .args(["bootstrap", &domain, &plist_str])
                    .output();
            }
            _ => {}
        }
        return;
    }

    match action {
        "start" => {
            thread::spawn(|| {
                let _ = Command::new("/usr/bin/open")
                    .args(["-a", "Ollama"])
                    .status();
            });
        }
        "stop" => {
            thread::spawn(|| {
                let _ = Command::new("/usr/bin/osascript")
                    .args(["-e", "tell application \"Ollama\" to quit"])
                    .status();
                let _ = Command::new("/usr/bin/pkill")
                    .args(["-x", "ollama"])
                    .status();
            });
        }
        "restart" => {
            let _ = Command::new("/usr/bin/osascript")
                .args(["-e", "tell application \"Ollama\" to quit"])
                .output();
            let _ = Command::new("/usr/bin/pkill")
                .args(["-x", "ollama"])
                .output();
            thread::sleep(Duration::from_millis(1000));
            thread::spawn(|| {
                let _ = Command::new("/usr/bin/open")
                    .args(["-a", "Ollama"])
                    .status();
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

pub(crate) fn ollama_plist_backup_path(plist: &Path) -> PathBuf {
    let mut os = plist.as_os_str().to_os_string();
    os.push(".exis-backup");
    PathBuf::from(os)
}

fn has_valid_plist_backup(plist: &Path) -> bool {
    fs::symlink_metadata(ollama_plist_backup_path(plist))
        .map(|m| m.file_type().is_file() && !m.file_type().is_symlink())
        .unwrap_or(false)
}

pub(crate) fn backup_ollama_plist_if_missing(plist: &Path) -> Result<PathBuf, String> {
    let src_meta =
        fs::symlink_metadata(plist).map_err(|e| format!("Ollama plist okunamadı: {e}"))?;
    if src_meta.file_type().is_symlink() || !src_meta.file_type().is_file() {
        return Err("Güvenlik ihlali: Ollama plist geçerli bir normal dosya değil.".into());
    }

    let backup = ollama_plist_backup_path(plist);
    if let Ok(bmeta) = fs::symlink_metadata(&backup) {
        if bmeta.file_type().is_symlink() || !bmeta.file_type().is_file() {
            return Err("Güvenlik ihlali: Yedek dosya geçerli bir normal dosya değil.".into());
        }
        // Keep the pristine pre-EXIS backup intact across repeated saves
        return Ok(backup);
    }

    let data = fs::read(plist).map_err(|e| format!("Ollama plist yedeklenemedi: {e}"))?;
    let mut tmp_os = backup.as_os_str().to_os_string();
    tmp_os.push(format!(".tmp.{}", std::process::id()));
    let tmp = PathBuf::from(tmp_os);
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        opts.mode(0o600);
    }
    let mut f = opts
        .open(&tmp)
        .map_err(|e| format!("Yedek geçici dosyası oluşturulamadı: {e}"))?;
    if let Err(e) = f.write_all(&data).and_then(|_| f.sync_all()) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Yedek dosyası yazılamadı: {e}"));
    }
    drop(f);
    fs::rename(&tmp, &backup).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Ollama plist yedeği kaydedilemedi: {e}")
    })?;
    Ok(backup)
}

pub(crate) fn restore_ollama_plist_from_backup(plist: &Path) -> Result<(), String> {
    let src_meta =
        fs::symlink_metadata(plist).map_err(|e| format!("Ollama plist bulunamadı: {e}"))?;
    if src_meta.file_type().is_symlink() || !src_meta.file_type().is_file() {
        return Err("Güvenlik ihlali: Hedef Ollama plist normal dosya değil.".into());
    }

    let backup = ollama_plist_backup_path(plist);
    let bmeta = fs::symlink_metadata(&backup)
        .map_err(|_| "Geri yüklenecek Ollama plist yedeği bulunamadı.".to_string())?;
    if bmeta.file_type().is_symlink() || !bmeta.file_type().is_file() {
        return Err("Güvenlik ihlali: Yedek dosya normal dosya değil.".into());
    }

    #[cfg(target_os = "macos")]
    {
        let lint_ok = Command::new("/usr/bin/plutil")
            .args(["-lint", "-s", &backup.to_string_lossy()])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !lint_ok {
            return Err("Yedek plist dosyası bozuk olduğu için geri yükleme iptal edildi.".into());
        }
    }

    let data = fs::read(&backup).map_err(|e| format!("Yedek dosyası okunamadı: {e}"))?;
    let mut tmp_os = plist.as_os_str().to_os_string();
    tmp_os.push(format!(".restore.tmp.{}", std::process::id()));
    let tmp = PathBuf::from(tmp_os);
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        opts.mode(0o644);
    }
    let mut f = opts
        .open(&tmp)
        .map_err(|e| format!("Geri yükleme geçici dosyası oluşturulamadı: {e}"))?;
    if let Err(e) = f.write_all(&data).and_then(|_| f.sync_all()) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Geri yükleme dosyası yazılamadı: {e}"));
    }
    drop(f);
    fs::rename(&tmp, plist).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Ollama plist geri yüklenemedi: {e}")
    })?;
    let _ = fs::remove_file(&backup);
    Ok(())
}

fn get_ollama_tuning_impl() -> OllamaTuning {
    let custom_plist = find_ollama_launch_agent().map(|(_, p)| p);
    let has_plist_backup = custom_plist.as_deref().is_some_and(has_valid_plist_backup);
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
        has_plist_backup,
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
        has_plist_backup: tuning.has_plist_backup,
    }
}

#[tauri::command]
pub(crate) async fn set_ollama_tuning(
    tuning: OllamaTuning,
    restart_ollama: bool,
) -> Result<OllamaTuning, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<OllamaTuning, String> {
        let safe = sanitize_ollama_tuning(&tuning);
        let fa_val = if safe.flash_attention { "1" } else { "0" };
        let pairs = [
            ("OLLAMA_FLASH_ATTENTION", fa_val),
            ("OLLAMA_KV_CACHE_TYPE", safe.kv_cache_type.as_str()),
            ("OLLAMA_KEEP_ALIVE", safe.keep_alive.as_str()),
            ("OLLAMA_MAX_LOADED_MODELS", safe.max_loaded_models.as_str()),
            ("OLLAMA_NUM_PARALLEL", safe.num_parallel.as_str()),
        ];
        if let Some((_, plist)) = find_ollama_launch_agent() {
            // Fail-closed: always create backup before mutating user's Ollama LaunchAgent plist
            backup_ollama_plist_if_missing(&plist)?;
            for (k, v) in pairs {
                write_plist_env(&plist, k, v);
            }
        }
        for (k, v) in pairs {
            let _ = Command::new("/bin/launchctl")
                .args(["setenv", k, v])
                .output();
        }
        if restart_ollama {
            control_ollama_impl("restart");
            invalidate_installed_models_cache();
        }
        Ok(get_ollama_tuning_impl())
    })
    .await
    .map_err(|e| format!("Ollama ayarları kaydedilemedi: {e}"))?
}

#[tauri::command]
pub(crate) async fn restore_ollama_plist_backup(
    restart_ollama: bool,
) -> Result<OllamaTuning, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<OllamaTuning, String> {
        let Some((_, plist)) = find_ollama_launch_agent() else {
            return Err("Ollama LaunchAgent plist dosyası bulunamadı.".into());
        };
        restore_ollama_plist_from_backup(&plist)?;

        // Sync launchctl session env vars with the restored plist
        for key in [
            "OLLAMA_FLASH_ATTENTION",
            "OLLAMA_KV_CACHE_TYPE",
            "OLLAMA_KEEP_ALIVE",
            "OLLAMA_MAX_LOADED_MODELS",
            "OLLAMA_NUM_PARALLEL",
        ] {
            let restored_val = read_plist_env(&plist, key);
            if restored_val.is_empty() {
                let _ = Command::new("/bin/launchctl")
                    .args(["unsetenv", key])
                    .output();
            } else {
                let _ = Command::new("/bin/launchctl")
                    .args(["setenv", key, &restored_val])
                    .output();
            }
        }

        if restart_ollama {
            control_ollama_impl("restart");
            invalidate_installed_models_cache();
        }
        Ok(get_ollama_tuning_impl())
    })
    .await
    .map_err(|e| format!("Ollama plist geri yüklenemedi: {e}"))?
}

#[tauri::command]
pub(crate) async fn copy_text(text: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        if let Ok(mut child) = Command::new("/usr/bin/pbcopy")
            .stdin(Stdio::piped())
            .spawn()
        {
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
        let _ = Command::new("/usr/bin/open")
            .args(["-a", "Activity Monitor"])
            .status();
    });
}

#[tauri::command]
pub(crate) fn hide_window(app: tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
}

#[tauri::command]
pub(crate) async fn get_unified_models(
    extra_dirs: Option<Vec<String>>,
) -> Result<exis_providers::UnifiedModelInventory, String> {
    let extra: Vec<PathBuf> = extra_dirs
        .unwrap_or_default()
        .into_iter()
        .map(PathBuf::from)
        .collect();
    tauri::async_runtime::spawn_blocking(move || {
        let reg = exis_providers::ProviderRegistry::default_local(extra);
        reg.collect_inventory()
    })
    .await
    .map_err(|e| format!("Birleşik model envanteri okunamadı: {e}"))
}

#[tauri::command]
pub(crate) async fn inspect_model_metadata(
    provider: exis_providers::ProviderKind,
    model_id: String,
    extra_dirs: Option<Vec<String>>,
) -> Result<Option<exis_providers::ModelArchMetadata>, String> {
    let extra: Vec<PathBuf> = extra_dirs
        .unwrap_or_default()
        .into_iter()
        .map(PathBuf::from)
        .collect();
    tauri::async_runtime::spawn_blocking(move || {
        let reg = exis_providers::ProviderRegistry::default_local(extra);
        reg.inspect_metadata(provider, &model_id)
    })
    .await
    .map_err(|e| format!("Model üst verisi okunamadı: {e}"))
}

#[tauri::command]
pub(crate) async fn plan_model_delete(
    provider: exis_providers::ProviderKind,
    model_id: String,
    mode: exis_core::ref_count::DeleteMode,
    extra_dirs: Option<Vec<String>>,
) -> Result<exis_core::ref_count::DeletePlan, String> {
    let extra: Vec<PathBuf> = extra_dirs
        .unwrap_or_default()
        .into_iter()
        .map(PathBuf::from)
        .collect();
    tauri::async_runtime::spawn_blocking(move || {
        let reg = exis_providers::ProviderRegistry::default_local(extra);
        reg.plan_delete(provider, &model_id, mode)
    })
    .await
    .map_err(|e| format!("Silme planı hesaplanamadı: {e}"))?
}

#[tauri::command]
pub(crate) async fn apply_model_delete(
    provider: exis_providers::ProviderKind,
    model_id: String,
    mode: exis_core::ref_count::DeleteMode,
    confirmed: Option<bool>,
    second_confirm: Option<bool>,
    extra_dirs: Option<Vec<String>>,
) -> Result<exis_providers::DeleteOutcome, String> {
    let c1 = confirmed.unwrap_or(false);
    let c2 = second_confirm.unwrap_or(false);
    let extra: Vec<PathBuf> = extra_dirs
        .unwrap_or_default()
        .into_iter()
        .map(PathBuf::from)
        .collect();
    tauri::async_runtime::spawn_blocking(move || {
        let reg = exis_providers::ProviderRegistry::default_local(extra);
        let outcome = reg.apply_delete(provider, &model_id, mode, c1, c2)?;
        invalidate_installed_models_cache();
        Ok(outcome)
    })
    .await
    .map_err(|e| format!("Model silme görevi başarısız: {e}"))?
}

#[tauri::command]
pub(crate) async fn unload_provider_model(
    provider: exis_providers::ProviderKind,
    model_id: String,
) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let reg = exis_providers::ProviderRegistry::default_local(Vec::new());
        let ok = reg.unload(provider, &model_id)?;
        invalidate_installed_models_cache();
        Ok(ok)
    })
    .await
    .map_err(|e| format!("Model bellekten çıkarılamadı: {e}"))?
}

#[tauri::command]
pub(crate) async fn reveal_model_in_finder(
    path: String,
    extra_dirs: Option<Vec<String>>,
) -> Result<(), String> {
    let extra: Vec<PathBuf> = extra_dirs
        .unwrap_or_default()
        .into_iter()
        .map(PathBuf::from)
        .collect();
    tauri::async_runtime::spawn_blocking(move || {
        let reg = exis_providers::ProviderRegistry::default_local(extra);
        reg.reveal_validated_path(&path)
    })
    .await
    .map_err(|e| format!("Finder açılamadı: {e}"))?
}

fn default_tx_engine() -> Result<exis_core::TransactionEngine, String> {
    let paths = exis_macos::ExisPaths::current()
        .ok_or_else(|| "HOME dizini okunamadığı için işlem günlüğü açılamadı.".to_string())?;
    Ok(exis_core::TransactionEngine::new(
        paths.backups_dir,
        paths.journal_file,
    ))
}

fn ollama_tuning_to_map(t: &OllamaTuning) -> std::collections::BTreeMap<String, String> {
    let mut m = std::collections::BTreeMap::new();
    m.insert(
        "OLLAMA_FLASH_ATTENTION".into(),
        if t.flash_attention { "1" } else { "0" }.into(),
    );
    m.insert("OLLAMA_KV_CACHE_TYPE".into(), t.kv_cache_type.clone());
    m.insert("OLLAMA_KEEP_ALIVE".into(), t.keep_alive.clone());
    m.insert(
        "OLLAMA_MAX_LOADED_MODELS".into(),
        t.max_loaded_models.clone(),
    );
    m.insert("OLLAMA_NUM_PARALLEL".into(), t.num_parallel.clone());
    m
}

#[tauri::command]
pub(crate) async fn diagnose_model_fit(
    input: exis_core::ModelMemoryInput,
) -> Result<exis_core::ModelFitDiagnosis, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mem = exis_macos::read_system_memory();
        let (total_ram, avail_ram) = mem
            .value()
            .map(|m| (m.total_bytes, m.available_bytes))
            .unwrap_or((0, 0));
        let metal = exis_macos::read_metal_gpu_info();
        let gpu_budget = metal
            .recommended_max_working_set_bytes
            .copied_value()
            .unwrap_or(0);
        let loaded_bytes: u64 = fetch_ollama_loaded()
            .unwrap_or_default()
            .iter()
            .map(|m| m.size)
            .sum();
        let hw = exis_core::HardwareBudgetInput {
            total_ram_bytes: total_ram,
            available_ram_bytes: avail_ram,
            reclaimable_loaded_ai_bytes: loaded_bytes,
            metal_gpu_budget_bytes: gpu_budget,
        };
        exis_core::evaluate_model_fit(&input, &hw)
    })
    .await
    .map_err(|e| format!("Model sığma teşhisi başarısız: {e}"))
}

#[tauri::command]
pub(crate) fn estimate_local_savings(
    input: exis_core::CloudSavingsInput,
) -> exis_core::CloudSavingsEstimate {
    exis_core::estimate_cloud_savings(&input)
}

#[tauri::command]
pub(crate) fn list_optimization_profiles() -> Vec<exis_core::OptimizationProfile> {
    exis_core::builtin_optimization_profiles()
}

#[tauri::command]
pub(crate) async fn run_model_benchmark(
    req: exis_bench::BenchmarkRequest,
) -> Result<exis_bench::BenchmarkResult, String> {
    tauri::async_runtime::spawn_blocking(move || exis_bench::run_benchmark(&req))
        .await
        .map_err(|e| format!("Hız testi görevi başarısız: {e}"))?
}

#[tauri::command]
pub(crate) async fn preview_ollama_transaction(
    tuning: OllamaTuning,
) -> Result<exis_core::ConfigDiff, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let safe = sanitize_ollama_tuning(&tuning);
        let current = get_ollama_tuning_impl();
        let target = find_ollama_launch_agent()
            .map(|(_, p)| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "launchctl (oturum ortam değişkenleri)".into());
        exis_core::ConfigDiff::from_maps(
            target,
            "Ollama AI bellek ve hız optimizasyonu",
            &ollama_tuning_to_map(&current),
            &ollama_tuning_to_map(&safe),
        )
    })
    .await
    .map_err(|e| format!("Değişiklik önizlemesi hazırlanamadı: {e}"))
}

fn is_ollama_loopback_healthy() -> bool {
    local_http_agent(Duration::from_millis(600))
        .get("http://127.0.0.1:11434/api/version")
        .call()
        .is_ok()
}

fn is_ollama_transaction_target(target_path: &str) -> bool {
    let file_name = Path::new(target_path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    file_name == "ollama-env.json" || target_path.ends_with(".plist")
}

/// Resyncs `launchctl` for a restored `TransactionEngine` target and returns `true`
/// only when an Ollama target (`.plist` or `ollama-env.json`) was affected.
fn sync_launchctl_from_restored_target(rec: &exis_core::JournalEntry) -> bool {
    let path = Path::new(&rec.target_path);
    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");

    if file_name == "launch-agents-state.json" {
        if let Ok(home) = resolve_home_dir() {
            let _ = exis_macos::launch_agents::sync_launch_agents_from_file(&home, path, &rec.diff);
        }
        return false;
    }

    let keys = [
        "OLLAMA_FLASH_ATTENTION",
        "OLLAMA_KV_CACHE_TYPE",
        "OLLAMA_KEEP_ALIVE",
        "OLLAMA_MAX_LOADED_MODELS",
        "OLLAMA_NUM_PARALLEL",
    ];
    if rec.target_path.ends_with(".plist") {
        let is_regular = fs::symlink_metadata(path)
            .map(|m| m.file_type().is_file() && !m.file_type().is_symlink())
            .unwrap_or(false);
        for key in keys {
            let val = if is_regular {
                read_plist_env(path, key)
            } else {
                String::new()
            };
            if val.is_empty() {
                let _ = Command::new("/bin/launchctl")
                    .args(["unsetenv", key])
                    .output();
            } else {
                let _ = Command::new("/bin/launchctl")
                    .args(["setenv", key, &val])
                    .output();
            }
        }
        return true;
    }
    if file_name == "ollama-env.json" {
        let map: std::collections::BTreeMap<String, String> = fs::symlink_metadata(path)
            .ok()
            .filter(|m| m.file_type().is_file() && !m.file_type().is_symlink())
            .and_then(|_| fs::read_to_string(path).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        for key in keys {
            if let Some(val) = map.get(key).filter(|v| !v.is_empty()) {
                let _ = Command::new("/bin/launchctl")
                    .args(["setenv", key, val])
                    .output();
            } else {
                let _ = Command::new("/bin/launchctl")
                    .args(["unsetenv", key])
                    .output();
            }
        }
        return true;
    }

    is_ollama_transaction_target(&rec.target_path)
}

#[tauri::command]
pub(crate) async fn apply_ollama_transaction(
    tuning: OllamaTuning,
    restart_ollama: bool,
    confirmed: Option<bool>,
) -> Result<exis_core::JournalEntry, String> {
    if !confirmed.unwrap_or(false) {
        return Err("Değişiklikleri uygulamak için açık kullanıcı onayı gereklidir.".into());
    }
    tauri::async_runtime::spawn_blocking(move || -> Result<exis_core::JournalEntry, String> {
        let safe = sanitize_ollama_tuning(&tuning);
        let current = get_ollama_tuning_impl();
        let engine = default_tx_engine()?;
        let fa_val = if safe.flash_attention { "1" } else { "0" };
        let pairs = [
            ("OLLAMA_FLASH_ATTENTION", fa_val),
            ("OLLAMA_KV_CACHE_TYPE", safe.kv_cache_type.as_str()),
            ("OLLAMA_KEEP_ALIVE", safe.keep_alive.as_str()),
            ("OLLAMA_MAX_LOADED_MODELS", safe.max_loaded_models.as_str()),
            ("OLLAMA_NUM_PARALLEL", safe.num_parallel.as_str()),
        ];

        let was_running = is_ollama_loopback_healthy();
        let (target_file, new_bytes, file_mode, summary) =
            if let Some((_, plist)) = find_ollama_launch_agent() {
                let staged = engine
                    .backups_dir()
                    .join(format!("staged-{}.plist", std::process::id()));
                fs::create_dir_all(engine.backups_dir())
                    .map_err(|e| format!("Geçici dizin açılamadı: {e}"))?;
                fs::copy(&plist, &staged).map_err(|e| format!("Plist kopyalanamadı: {e}"))?;
                for (k, v) in pairs {
                    write_plist_env(&staged, k, v);
                }
                let bytes =
                    fs::read(&staged).map_err(|e| format!("Yeni plist okunamadı: {e}"))?;
                let _ = fs::remove_file(&staged);
                let _ = backup_ollama_plist_if_missing(&plist);
                (
                    plist,
                    bytes,
                    0o644u32,
                    "Ollama LaunchAgent plist profili uygulandı",
                )
            } else {
                // Desktop Ollama.app without LaunchAgent plist: track SHA-256 snapshotted env JSON
                // via TransactionEngine and sync live macOS session env via launchctl setenv!
                let paths = exis_macos::ExisPaths::current()
                    .ok_or_else(|| "HOME dizini okunamadı.".to_string())?;
                let env_file = paths.app_support_dir.join("ollama-env.json");
                let bytes = serde_json::to_vec_pretty(&ollama_tuning_to_map(&safe))
                    .map_err(|e| format!("Profil JSON serileştirilemedi: {e}"))?;
                (
                    env_file,
                    bytes,
                    0o600u32,
                    "Ollama oturum profili (launchctl) uygulandı",
                )
            };

        let diff = exis_core::ConfigDiff::from_maps(
            target_file.to_string_lossy().to_string(),
            summary,
            &ollama_tuning_to_map(&current),
            &ollama_tuning_to_map(&safe),
        );

        let entry =
            engine.apply_atomic_with_health(&target_file, &new_bytes, &diff, file_mode, || {
                for (k, v) in pairs {
                    let _ = Command::new("/bin/launchctl")
                        .args(["setenv", k, v])
                        .output();
                }
                if restart_ollama && was_running {
                    control_ollama_impl("restart");
                    invalidate_installed_models_cache();
                    for _ in 0..8 {
                        if is_ollama_loopback_healthy() {
                            return Ok(());
                        }
                        thread::sleep(Duration::from_millis(750));
                    }
                    // Revert launchctl session vars before returning health-check error
                    for (k, v) in ollama_tuning_to_map(&current) {
                        let _ = Command::new("/bin/launchctl")
                            .args(["setenv", &k, &v])
                            .output();
                    }
                    return Err(
                        "Ollama yeniden başlatıldıktan sonra yanıt vermedi; önceki ayarlara dönüldü."
                            .into(),
                    );
                }
                Ok(())
            })?;
        Ok(entry)
    })
    .await
    .map_err(|e| format!("Atomik Ollama işlemi başarısız: {e}"))?
}

#[tauri::command]
pub(crate) async fn list_transaction_journal() -> Result<Vec<exis_core::JournalEntry>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let engine = default_tx_engine()?;
        engine.active_applied_entries()
    })
    .await
    .map_err(|e| format!("İşlem günlüğü okunamadı: {e}"))?
}

#[tauri::command]
pub(crate) async fn prune_transaction_history() -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let engine = default_tx_engine()?;
        engine.prune_reverted_history()
    })
    .await
    .map_err(|e| format!("Geçmiş temizlenemedi: {e}"))?
}

#[tauri::command]
pub(crate) async fn undo_last_transaction(
    restart_ollama: Option<bool>,
) -> Result<exis_core::JournalEntry, String> {
    let restart = restart_ollama.unwrap_or(true);
    tauri::async_runtime::spawn_blocking(move || {
        let engine = default_tx_engine()?;
        let rec = engine.undo_last()?;
        let ollama_changed = sync_launchctl_from_restored_target(&rec);
        if restart && ollama_changed && is_ollama_loopback_healthy() {
            control_ollama_impl("restart");
            invalidate_installed_models_cache();
        }
        Ok(rec)
    })
    .await
    .map_err(|e| format!("Son işlem geri alınamadı: {e}"))?
}

#[tauri::command]
pub(crate) async fn restore_transaction_point(
    tx_id: String,
    restart_ollama: Option<bool>,
) -> Result<exis_core::JournalEntry, String> {
    let restart = restart_ollama.unwrap_or(true);
    tauri::async_runtime::spawn_blocking(move || {
        let engine = default_tx_engine()?;
        let rec = engine.restore_to(&tx_id)?;
        let ollama_changed = sync_launchctl_from_restored_target(&rec);
        if restart && ollama_changed && is_ollama_loopback_healthy() {
            control_ollama_impl("restart");
            invalidate_installed_models_cache();
        }
        Ok(rec)
    })
    .await
    .map_err(|e| format!("Belirli noktaya dönülemedi: {e}"))?
}

#[tauri::command]
pub(crate) async fn restore_all_transactions(
    restart_ollama: Option<bool>,
) -> Result<Vec<exis_core::JournalEntry>, String> {
    let restart = restart_ollama.unwrap_or(true);
    tauri::async_runtime::spawn_blocking(move || {
        let engine = default_tx_engine()?;
        let recs = engine.restore_all_to_original()?;
        let mut ollama_changed = false;
        for rec in &recs {
            if sync_launchctl_from_restored_target(rec) {
                ollama_changed = true;
            }
        }
        if restart && ollama_changed && is_ollama_loopback_healthy() {
            control_ollama_impl("restart");
            invalidate_installed_models_cache();
        }
        Ok(recs)
    })
    .await
    .map_err(|e| format!("Tüm ayarlar orijinale döndürülemedi: {e}"))?
}

#[derive(Deserialize)]
pub(crate) struct RenderUiRequest {
    pub(crate) active_tab: String,
    pub(crate) show_onboarding: bool,
    pub(crate) loading: bool,
    pub(crate) error_message: Option<String>,
    pub(crate) selected_model_idx: Option<usize>,
    pub(crate) inventory: Option<exis_providers::UnifiedModelInventory>,
    pub(crate) fit_diagnosis: Option<exis_core::ModelFitDiagnosis>,
    #[serde(default)]
    pub(crate) kv_calc_class: Option<String>,
    #[serde(default)]
    pub(crate) kv_calc_precision: Option<String>,
    #[serde(default)]
    pub(crate) storage: Option<exis_core::StorageOverview>,
    #[serde(default)]
    pub(crate) app_leftover_plan: Option<exis_core::AppLeftoverPlan>,
    #[serde(default)]
    pub(crate) launch_agents: Option<Vec<exis_core::LaunchAgentItem>>,
    #[serde(default)]
    pub(crate) selected_profile_idx: Option<usize>,
    #[serde(default)]
    pub(crate) selected_bench_model: Option<String>,
    #[serde(default)]
    pub(crate) custom_prompt: Option<String>,
    #[serde(default)]
    pub(crate) bench_running: bool,
    pub(crate) bench_before: Option<exis_bench::BenchmarkResult>,
    pub(crate) bench_after: Option<exis_bench::BenchmarkResult>,
    pub(crate) pending_diff: Option<exis_core::ConfigDiff>,
    pub(crate) status_message: Option<String>,
    pub(crate) theme: Option<String>,
    pub(crate) force_refresh: Option<bool>,
}

#[derive(Serialize)]
pub(crate) struct RenderUiResponse {
    pub(crate) html: String,
    pub(crate) snapshot: SystemSnapshot,
}

fn resolve_home_dir() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| "HOME dizini okunamadı.".to_string())
}

fn cached_battery_health() -> Metric<exis_core::BatteryHealth> {
    static BAT_CACHE: std::sync::OnceLock<Mutex<(Instant, Metric<exis_core::BatteryHealth>)>> =
        std::sync::OnceLock::new();
    let cell =
        BAT_CACHE.get_or_init(|| Mutex::new((Instant::now(), exis_macos::read_battery_health())));
    let mut guard = cell.lock().unwrap_or_else(|e| e.into_inner());
    let ttl = if matches!(guard.1, Metric::Unsupported) {
        Duration::from_secs(300)
    } else {
        Duration::from_secs(30)
    };
    if guard.0.elapsed() >= ttl {
        guard.1 = exis_macos::read_battery_health();
        guard.0 = Instant::now();
    }
    guard.1.clone()
}

#[tauri::command]
pub(crate) async fn scan_storage_overview() -> Result<exis_core::StorageOverview, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let home = resolve_home_dir()?;
        Ok(exis_macos::scan_storage_overview(
            &home,
            Path::new("/Applications"),
        ))
    })
    .await
    .map_err(|e| format!("Depolama taraması başarısız: {e}"))?
}

#[tauri::command]
pub(crate) async fn scan_app_leftovers(
    app_path: String,
) -> Result<exis_core::AppLeftoverPlan, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let home = resolve_home_dir()?;
        exis_macos::scan_app_leftovers(&home, Path::new(&app_path))
    })
    .await
    .map_err(|e| format!("Uygulama artığı taraması başarısız: {e}"))?
}

#[tauri::command]
pub(crate) async fn trash_storage_paths(
    paths: Vec<String>,
    confirmed: Option<bool>,
) -> Result<exis_core::StorageCleanupResult, String> {
    let ok = confirmed.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || {
        let home = resolve_home_dir()?;
        exis_macos::trash_storage_paths(&home, &paths, ok)
    })
    .await
    .map_err(|e| format!("Çöp Kutusu temizliği başarısız: {e}"))?
}

#[tauri::command]
pub(crate) async fn reveal_storage_path(path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let home = resolve_home_dir()?;
        exis_macos::reveal_validated_storage_path(&home, &path)
    })
    .await
    .map_err(|e| format!("Finder açılamadı: {e}"))?
}

#[tauri::command]
pub(crate) async fn list_launch_agents() -> Result<Vec<exis_core::LaunchAgentItem>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let home = resolve_home_dir()?;
        Ok(exis_macos::list_user_launch_agents(&home))
    })
    .await
    .map_err(|e| format!("Başlangıç öğeleri listelenemedi: {e}"))?
}

#[tauri::command]
pub(crate) async fn toggle_launch_agent(
    plist_path: String,
    enable: bool,
    confirmed: Option<bool>,
) -> Result<exis_core::LaunchAgentItem, String> {
    let ok = confirmed.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || {
        let home = resolve_home_dir()?;
        let engine = default_tx_engine()?;
        exis_macos::toggle_user_launch_agent(&home, &plist_path, enable, ok, &engine)
    })
    .await
    .map_err(|e| format!("Başlangıç öğesi güncellenemedi: {e}"))?
}

fn build_debug_report_text(
    snap: &SystemSnapshot,
    battery: &Metric<exis_core::BatteryHealth>,
) -> String {
    let mem_line = match &snap.memory_metric {
        Metric::Value(m) => format!(
            "{:.1}% ({} / {}, Free: {}, Swap: {})",
            m.used_pct,
            exis_ui::fmt_bytes(m.used_bytes),
            exis_ui::fmt_bytes(m.total_bytes),
            exis_ui::fmt_bytes(m.available_bytes),
            exis_ui::fmt_bytes(m.swap_used_bytes)
        ),
        _ => "Unavailable".into(),
    };
    let gpu_budget = snap
        .gpu_budget_metric
        .copied_value()
        .map(exis_ui::fmt_bytes)
        .unwrap_or_else(|| "Unavailable".into());
    let bat_line = match battery {
        Metric::Value(b) => format!(
            "{:.1}% health ({} cycles, {}% charge)",
            b.max_capacity_pct, b.cycle_count, b.current_charge_pct
        ),
        Metric::Unsupported => "Desktop Mac (No Battery)".into(),
        Metric::Unavailable(_) => "Unavailable".into(),
    };
    format!(
        "=== EXIS v{} DIAGNOSTIC REPORT ===\nHardware : {} ({}) · macOS {}\nMemory   : {} [Pressure: {}]\nMetal GPU: {} (Working Set Budget: {})\nStorage  : {} free / {}\nBattery  : {}\nSensors  : {} active\nLegacyHelper: {} ({})\n",
        env!("CARGO_PKG_VERSION"),
        snap.chip_name,
        snap.model_id,
        snap.os_version,
        mem_line,
        snap.mem_pressure,
        snap.gpu_model,
        gpu_budget,
        exis_ui::fmt_bytes(snap.ssd_avail),
        exis_ui::fmt_bytes(snap.ssd_total),
        bat_line,
        snap.sensors.len(),
        snap.legacy_fan_helper.present,
        snap.legacy_fan_helper.status_code,
    )
}

fn read_or_seed_telemetry_history(
    h: &mut exis_core::TelemetryRingBuffer,
    ram_pct: Option<f64>,
    gpu_pct: Option<f64>,
    cpu_temp_c: Option<f64>,
) -> exis_core::TelemetryHistory {
    let current = h.snapshot();
    if current.ram_pct.is_empty() {
        h.push(ram_pct, gpu_pct, cpu_temp_c);
        h.snapshot()
    } else {
        current
    }
}

#[tauri::command]
pub(crate) async fn render_exis_ui(
    state: State<'_, AppState>,
    req: RenderUiRequest,
) -> Result<RenderUiResponse, String> {
    let cfg = state
        .config
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let history_arc = Arc::clone(&state.telemetry_history);
    let safe = state.safety_override.load(Ordering::Relaxed);
    let boost = state.ai_boost_active.load(Ordering::Relaxed);
    let t_state = ThermalPhase::from_u8(state.thermal_phase.load(Ordering::Relaxed))
        .as_str()
        .to_string();

    tauri::async_runtime::spawn_blocking(move || {
        let snap = collect_snapshot_with_options(
            &cfg,
            safe,
            boost,
            t_state,
            req.force_refresh.unwrap_or(false),
        );
        let battery = cached_battery_health();
        let history = {
            let mut h = history_arc.lock().unwrap_or_else(|e| e.into_inner());
            read_or_seed_telemetry_history(
                &mut h,
                snap.memory_metric.value().map(|m| m.used_pct),
                snap.gpu_utilization_metric.copied_value().map(f64::from),
                snap.cpu_temp_metric.copied_value(),
            )
        };
        let debug_report = build_debug_report_text(&snap, &battery);
        let tuning = get_ollama_tuning_impl();
        let (journal, archived_journal_count) = default_tx_engine()
            .map(|e| {
                let active = e.active_applied_entries().unwrap_or_default();
                let all_len = e.list_entries().map(|v| v.len()).unwrap_or(0);
                let archived = all_len.saturating_sub(active.len());
                (active, archived)
            })
            .unwrap_or_else(|_| (Vec::new(), 0));

        let cloud_savings = req
            .bench_after
            .as_ref()
            .or(req.bench_before.as_ref())
            .map(|b| {
                exis_core::estimate_cloud_savings(&exis_core::CloudSavingsInput {
                    local_input_tokens: b.prompt_tokens,
                    local_output_tokens: b.eval_tokens,
                    cloud_input_usd_per_1m: 3.0,
                    cloud_output_usd_per_1m: 15.0,
                })
            });

        let ui_snap = exis_ui::UiSnapshotSummary {
            chip_name: snap.chip_name.clone(),
            memory: snap.memory_metric.clone(),
            gpu_budget_bytes: snap.gpu_budget_metric.clone(),
            gpu_utilization_pct: snap.gpu_utilization_metric.clone().map(f64::from),
            cpu_temp_c: snap.cpu_temp_metric.clone(),
            gpu_temp_c: snap.gpu_temp_metric.clone(),
            battery,
            history,
            mem_pressure: snap.mem_pressure.clone(),
            ssd_avail_bytes: snap.ssd_avail,
            ssd_total_bytes: snap.ssd_total,
            sensors: snap.sensors.clone(),
            legacy_helper: snap.legacy_fan_helper.clone(),
            engines: snap
                .engines
                .iter()
                .map(|e| exis_ui::UiEngineItem {
                    name: e.name.clone(),
                    detail: e.detail.clone(),
                    active: e.active_workload,
                })
                .collect(),
            loaded_models: snap
                .ollama_loaded
                .iter()
                .map(|m| (m.name.clone(), m.size))
                .collect(),
            installed_ollama_models: snap
                .installed_models
                .iter()
                .map(|m| m.name.clone())
                .collect(),
            top_procs: snap
                .top_procs
                .iter()
                .map(|p| exis_ui::UiProcItem {
                    name: p.name.clone(),
                    mem_bytes: p.mem_bytes,
                    can_close: p.can_close,
                })
                .collect(),
            cleanable_apps: snap
                .cleanable_apps
                .iter()
                .map(|p| exis_ui::UiProcItem {
                    name: p.name.clone(),
                    mem_bytes: p.mem_bytes,
                    can_close: p.can_close,
                })
                .collect(),
            ports: snap
                .ports
                .iter()
                .map(|p| exis_ui::UiPortItem {
                    name: p.name.clone(),
                    port: p.port,
                    open: p.open,
                    latency_ms: p.latency_ms.unwrap_or(0),
                })
                .collect(),
            launch_at_login: snap.launch_at_login,
            debug_report,
            updated_time_str: String::new(),
        };

        let load_state = if req.loading {
            exis_ui::LoadState::Loading
        } else if let Some(err) = req.error_message {
            exis_ui::LoadState::Error(err)
        } else {
            exis_ui::LoadState::Ready
        };

        let ui_input = exis_ui::UiRenderInput {
            lang: exis_ui::Lang::parse(&cfg.lang),
            app_version: env!("CARGO_PKG_VERSION").into(),
            active_tab: exis_ui::TabId::parse(&req.active_tab),
            show_onboarding: req.show_onboarding,
            load_state,
            snapshot: Some(ui_snap),
            inventory: req.inventory,
            selected_model_idx: req.selected_model_idx,
            fit_diagnosis: req.fit_diagnosis,
            kv_calc_class: req.kv_calc_class.unwrap_or_else(|| "8b".into()),
            kv_calc_precision: req.kv_calc_precision.unwrap_or_else(|| "q8_0".into()),
            storage: req.storage,
            app_leftover_plan: req.app_leftover_plan,
            launch_agents: req.launch_agents.unwrap_or_default(),
            profiles: exis_core::builtin_optimization_profiles(),
            selected_profile_idx: req.selected_profile_idx,
            selected_bench_model: req.selected_bench_model,
            custom_prompt: req.custom_prompt.unwrap_or_default(),
            bench_running: req.bench_running,
            bench_before: req.bench_before,
            bench_after: req.bench_after,
            ollama_tuning: Some(exis_ui::UiOllamaTuning {
                flash_attention: tuning.flash_attention,
                kv_cache_type: tuning.kv_cache_type,
                keep_alive: tuning.keep_alive,
                max_loaded_models: tuning.max_loaded_models,
                num_parallel: tuning.num_parallel,
                has_plist_backup: tuning.has_plist_backup,
            }),
            pending_diff: req.pending_diff,
            journal,
            archived_journal_count,
            cloud_savings,
            status_message: req.status_message,
            prefs: exis_ui::UiPrefsView {
                theme: req.theme.unwrap_or_else(|| "system".into()),
                refresh_secs: cfg.refresh_secs,
                temp_unit_f: cfg.use_fahrenheit,
                temp_precise: cfg.precise_temp,
                hide_system_procs: cfg.hide_system_procs,
                show_dock_icon: cfg.show_dock_icon,
                bar_show_ram: cfg.bar_show_ram,
                bar_show_temp: cfg.bar_show_temp,
                bar_show_ai: cfg.bar_show_ai,
                swap_alert_gb: cfg.swap_alert_gb,
            },
        };

        let html = exis_ui::render_app(&ui_input);
        RenderUiResponse {
            html,
            snapshot: snap,
        }
    })
    .await
    .map_err(|e| format!("Arayüz oluşturulamadı: {e}"))
}

#[tauri::command]
pub(crate) async fn plan_exis_uninstall() -> Result<exis_macos::UninstallPlan, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let home = std::env::var_os("HOME")
            .filter(|h| !h.is_empty())
            .ok_or_else(|| "HOME dizini okunamadı.".to_string())?;
        let home_path = PathBuf::from(home);
        let paths = exis_macos::ExisPaths::from_home(&home_path);
        Ok(exis_macos::plan_exis_uninstall(&paths, &home_path))
    })
    .await
    .map_err(|e| format!("Kaldırma planı oluşturulamadı: {e}"))?
}

#[tauri::command]
pub(crate) async fn apply_exis_uninstall(
    req: exis_macos::UninstallRequest,
) -> Result<exis_macos::UninstallReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let home = std::env::var_os("HOME")
            .filter(|h| !h.is_empty())
            .ok_or_else(|| "HOME dizini okunamadı.".to_string())?;
        let home_path = PathBuf::from(home);
        let paths = exis_macos::ExisPaths::from_home(&home_path);
        exis_macos::apply_exis_uninstall(&paths, &home_path, &req)
    })
    .await
    .map_err(|e| format!("EXIS kaldırma görevi başarısız: {e}"))?
}

#[tauri::command]
pub(crate) async fn quit_app(app: tauri::AppHandle) {
    app.exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ollama_target_classifier_excludes_launch_agent_state_file() {
        assert!(!is_ollama_transaction_target(
            "/Users/tester/Library/Application Support/com.mduhanfindikci.exis/launch-agents-state.json"
        ));
        assert!(is_ollama_transaction_target(
            "/Users/tester/Library/Application Support/com.mduhanfindikci.exis/ollama-env.json"
        ));
        assert!(is_ollama_transaction_target(
            "/Users/tester/Library/LaunchAgents/com.ollama.serve.plist"
        ));
    }

    #[test]
    fn render_telemetry_history_seeds_once_without_double_pushing() {
        let mut buf = exis_core::TelemetryRingBuffer::new(60);

        let first = read_or_seed_telemetry_history(&mut buf, Some(51.2), Some(18.0), Some(47.5));
        assert_eq!(first.ram_pct, vec![51.2]);
        assert_eq!(first.gpu_pct, vec![18.0]);
        assert_eq!(first.cpu_temp_c, vec![47.5]);

        // Subsequent UI clicks/renders must strictly read without appending duplicate samples
        let second = read_or_seed_telemetry_history(&mut buf, Some(62.4), Some(44.0), Some(55.0));
        assert_eq!(second, first);
    }
}
