use crate::launch_agents::{
    apply_launch_agent_sync_actions, plan_launch_agent_sync_from_file, LaunchAgentSyncAction,
};
use crate::legacy_helper::audit_legacy_fan_helper_at;
use crate::paths::ExisPaths;
use crate::trash::move_to_trash;
use exis_core::{JournalEntry, TransactionEngine};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const OLLAMA_ENV_KEYS: [&str; 5] = [
    "OLLAMA_FLASH_ATTENTION",
    "OLLAMA_KV_CACHE_TYPE",
    "OLLAMA_KEEP_ALIVE",
    "OLLAMA_MAX_LOADED_MODELS",
    "OLLAMA_NUM_PARALLEL",
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UninstallLaunchctlSyncPlan {
    /// `Some(value)` => `/bin/launchctl setenv <key> <value>`; `None` => `unsetenv <key>`.
    pub ollama_env: BTreeMap<String, Option<String>>,
    /// Verified non-Apple `~/Library/LaunchAgents/*.plist` enable/disable actions.
    pub launch_agent_actions: Vec<LaunchAgentSyncAction>,
}

fn is_real_user_home(home: &Path) -> bool {
    let Some(env_home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) else {
        return false;
    };
    match (
        fs::canonicalize(home),
        fs::canonicalize(Path::new(&env_home)),
    ) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn read_plist_env_safely(plist: &Path, key: &str) -> Option<String> {
    let meta = fs::symlink_metadata(plist).ok()?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return None;
    }
    let cmd = format!("Print :EnvironmentVariables:{key}");
    let plist_str = plist.to_string_lossy().to_string();
    Command::new("/usr/libexec/PlistBuddy")
        .args(["-c", &cmd, &plist_str])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
}

fn read_json_map_safely(path: &Path) -> Option<BTreeMap<String, String>> {
    let meta = fs::symlink_metadata(path).ok()?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return None;
    }
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

/// Computes all `launchctl` env and LaunchAgent resync operations required after
/// `TransactionEngine::restore_all_to_original()` restores files (and BEFORE `app_support_dir`
/// is removed). Purely reads restored files without mutating host `launchd`.
pub fn plan_uninstall_launchctl_resync(
    home: &Path,
    restored: &[JournalEntry],
) -> UninstallLaunchctlSyncPlan {
    let mut plan = UninstallLaunchctlSyncPlan::default();
    let mut agent_by_label: BTreeMap<String, LaunchAgentSyncAction> = BTreeMap::new();

    for rec in restored {
        let path = Path::new(&rec.target_path);
        let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");

        if file_name == "launch-agents-state.json" {
            for action in plan_launch_agent_sync_from_file(home, path, &rec.diff) {
                agent_by_label.insert(action.label.clone(), action);
            }
        } else if file_name == "ollama-env.json" {
            let map = read_json_map_safely(path).unwrap_or_default();
            for key in OLLAMA_ENV_KEYS {
                let val = map.get(key).filter(|v| !v.is_empty()).cloned();
                plan.ollama_env.insert(key.to_string(), val);
            }
        } else if rec.target_path.ends_with(".plist") {
            let exists_regular = fs::symlink_metadata(path)
                .map(|m| m.file_type().is_file() && !m.file_type().is_symlink())
                .unwrap_or(false);
            for key in OLLAMA_ENV_KEYS {
                let val = if exists_regular {
                    read_plist_env_safely(path, key)
                } else {
                    None
                };
                plan.ollama_env.insert(key.to_string(), val);
            }
        }
    }

    plan.launch_agent_actions = agent_by_label.into_values().collect();
    plan
}

fn apply_uninstall_launchctl_resync(plan: &UninstallLaunchctlSyncPlan) {
    for (key, val_opt) in &plan.ollama_env {
        if let Some(val) = val_opt {
            let _ = Command::new("/bin/launchctl")
                .args(["setenv", key, val])
                .output();
        } else {
            let _ = Command::new("/bin/launchctl")
                .args(["unsetenv", key])
                .output();
        }
    }
    if !plan.launch_agent_actions.is_empty() {
        let _ = apply_launch_agent_sync_actions(&plan.launch_agent_actions);
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UninstallPathItem {
    pub label: String,
    pub path: String,
    pub exists: bool,
    pub size_bytes: u64,
    pub requires_admin: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UninstallPlan {
    pub exis_owned_paths: Vec<UninstallPathItem>,
    pub protected_user_ai_paths: Vec<String>,
    pub has_restorable_transactions: bool,
    pub has_keychain_item: bool,
    pub legacy_helper_present: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UninstallRequest {
    pub confirmed: bool,
    pub restore_exis_settings: bool,
    pub remove_app_bundle: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UninstallReport {
    pub restored_settings_count: usize,
    pub removed_paths: Vec<String>,
    pub skipped_paths: Vec<String>,
    pub protected_user_ai_paths: Vec<String>,
    pub keychain_removed: bool,
    pub legacy_helper_needs_admin_removal: bool,
}

fn dir_size_bytes(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.file_type().is_symlink() {
        return 0;
    }
    if meta.is_file() {
        return meta.len();
    }
    let mut total = 0u64;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            let Ok(m) = fs::symlink_metadata(&p) else {
                continue;
            };
            if m.file_type().is_symlink() {
                continue;
            }
            if m.is_dir() {
                stack.push(p);
            } else {
                total = total.saturating_add(m.len());
            }
        }
    }
    total
}

fn protected_user_ai_dirs(home: &Path) -> Vec<String> {
    let candidates = [
        home.join(".ollama"),
        home.join(".lmstudio"),
        home.join(".cache").join("huggingface"),
        home.join("Models"),
        home.join("jan"),
    ];
    candidates
        .into_iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect()
}

fn check_keychain_entry(service: &str) -> bool {
    Command::new("/usr/bin/security")
        .args(["find-generic-password", "-s", service])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Generates a 100% transparent, read-only preview of every EXIS-owned location vs protected user AI paths.
pub fn plan_exis_uninstall(paths: &ExisPaths, home: &Path) -> UninstallPlan {
    let items = [
        ("EXIS Config", &paths.config_dir, false),
        (
            "Legacy Config (localai-guard)",
            &paths.legacy_config_dir,
            false,
        ),
        (
            "Application Support (Backups & Journal)",
            &paths.app_support_dir,
            false,
        ),
        ("Preferences Plist", &paths.preferences_plist, false),
        ("Caches", &paths.caches_dir, false),
        ("Logs", &paths.logs_dir, false),
        ("LaunchAgent", &paths.launch_agent_plist, false),
        ("Application Bundle", &paths.app_bundle, false),
        (
            "Legacy Setuid Fan Helper",
            &paths.legacy_fan_helper_path,
            true,
        ),
    ];

    let exis_owned_paths = items
        .into_iter()
        .map(|(label, p, req_admin)| {
            let exists = fs::symlink_metadata(p).is_ok();
            UninstallPathItem {
                label: label.to_string(),
                path: p.to_string_lossy().to_string(),
                exists,
                size_bytes: if exists { dir_size_bytes(p) } else { 0 },
                requires_admin: req_admin,
            }
        })
        .collect();

    let engine = TransactionEngine::new(paths.backups_dir.clone(), paths.journal_file.clone());
    let has_restorable_transactions = engine
        .list_entries()
        .map(|v| !v.is_empty())
        .unwrap_or(false);

    let legacy_audit = audit_legacy_fan_helper_at(&paths.legacy_fan_helper_path);

    UninstallPlan {
        exis_owned_paths,
        protected_user_ai_paths: protected_user_ai_dirs(home),
        has_restorable_transactions,
        has_keychain_item: check_keychain_entry(&paths.keychain_service),
        legacy_helper_present: legacy_audit.present,
    }
}

fn remove_owned_path_safely(path: &Path) -> Result<bool, String> {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return Ok(false);
    };
    if meta.file_type().is_symlink() {
        fs::remove_file(path)
            .map_err(|e| format!("Sembolik bağ kaldırılamadı ({}): {e}", path.display()))?;
        return Ok(true);
    }
    if meta.is_dir() {
        fs::remove_dir_all(path)
            .map_err(|e| format!("Klasör kaldırılamadı ({}): {e}", path.display()))?;
    } else {
        fs::remove_file(path)
            .map_err(|e| format!("Dosya kaldırılamadı ({}): {e}", path.display()))?;
    }
    Ok(true)
}

/// Executes the Zero-Leftover EXIS Uninstaller strictly against `ExisPaths`:
/// 1. Optionally restores all EXIS AI/Ollama configuration changes from SHA-256 backups FIRST.
/// 2. Strictly NEVER touches user AI models (`~/.ollama`, `~/.lmstudio`, `~/.cache/huggingface`, etc.).
/// 3. Removes all EXIS-owned config, Application Support, Preferences, Caches, Logs, LaunchAgents, and optional Keychain item.
/// 4. Moves `/Applications/EXIS.app` to macOS Trash only if `req.remove_app_bundle` is explicitly true.
pub fn apply_exis_uninstall(
    paths: &ExisPaths,
    home: &Path,
    req: &UninstallRequest,
) -> Result<UninstallReport, String> {
    if !req.confirmed {
        return Err("EXIS kaldırma işlemi için açık kullanıcı onayı gereklidir.".into());
    }

    let real_home = is_real_user_home(home);

    let mut restored_settings_count = 0usize;
    if req.restore_exis_settings {
        let engine = TransactionEngine::new(paths.backups_dir.clone(), paths.journal_file.clone());
        if let Ok(restored) = engine.restore_all_to_original() {
            restored_settings_count = restored.len();
            let sync_plan = plan_uninstall_launchctl_resync(home, &restored);
            if real_home {
                apply_uninstall_launchctl_resync(&sync_plan);
            }
        }
    }

    // Unload LaunchAgent before deleting its plist (never fails the uninstall if already unloaded)
    if real_home && paths.launch_agent_plist.exists() {
        let uid = Command::new("/usr/bin/id")
            .arg("-u")
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "501".into());
        let domain = format!("gui/{uid}");
        let plist_str = paths.launch_agent_plist.to_string_lossy().to_string();
        let _ = Command::new("/bin/launchctl")
            .args(["bootout", &domain, &plist_str])
            .output();
    }

    let mut removed_paths = Vec::new();
    let mut skipped_paths = Vec::new();

    let user_owned_targets: [PathBuf; 7] = [
        paths.launch_agent_plist.clone(),
        paths.preferences_plist.clone(),
        paths.caches_dir.clone(),
        paths.logs_dir.clone(),
        paths.app_support_dir.clone(),
        paths.config_dir.clone(),
        paths.legacy_config_dir.clone(),
    ];

    for p in user_owned_targets {
        match remove_owned_path_safely(&p) {
            Ok(true) => removed_paths.push(p.to_string_lossy().to_string()),
            Ok(false) => {}
            Err(e) => skipped_paths.push(format!("{}: {e}", p.display())),
        }
    }

    // Remove Keychain generic password item if present (silent no-op if absent)
    let keychain_removed = Command::new("/usr/bin/security")
        .args(["delete-generic-password", "-s", &paths.keychain_service])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    // Move /Applications/EXIS.app to macOS Trash only if user explicitly selected it
    if req.remove_app_bundle && paths.app_bundle.exists() {
        match move_to_trash(&paths.app_bundle) {
            Ok(_) => removed_paths.push(paths.app_bundle.to_string_lossy().to_string()),
            Err(e) => skipped_paths.push(format!("{}: {e}", paths.app_bundle.display())),
        }
    }

    let legacy_helper_needs_admin_removal =
        audit_legacy_fan_helper_at(&paths.legacy_fan_helper_path).present;

    Ok(UninstallReport {
        restored_settings_count,
        removed_paths,
        skipped_paths,
        protected_user_ai_paths: protected_user_ai_dirs(home),
        keychain_removed,
        legacy_helper_needs_admin_removal,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use exis_core::ConfigDiff;
    use std::collections::BTreeMap;

    #[test]
    fn uninstaller_restores_settings_deletes_exis_paths_and_never_touches_user_ai_models() {
        let fake_home = std::env::temp_dir().join(format!("exis-uninst-{}", std::process::id()));
        let _ = fs::remove_dir_all(&fake_home);
        let paths = ExisPaths::from_home(&fake_home);

        // Populate EXIS-owned files
        fs::create_dir_all(&paths.config_dir).expect("mkdir config");
        fs::write(&paths.config_file, b"{}").expect("write config");
        fs::create_dir_all(&paths.caches_dir).expect("mkdir caches");
        fs::write(paths.caches_dir.join("cache.bin"), b"1234").expect("write cache");
        fs::create_dir_all(&paths.logs_dir).expect("mkdir logs");
        fs::write(paths.logs_dir.join("exis.log"), b"log").expect("write log");
        if let Some(par) = paths.preferences_plist.parent() {
            fs::create_dir_all(par).expect("mkdir prefs");
        }
        fs::write(&paths.preferences_plist, b"plist").expect("write prefs");

        // Create a real user AI model file AND a user Ollama plist modified by EXIS TransactionEngine
        let user_model = fake_home.join(".ollama/models/blobs/sha256-user-model");
        fs::create_dir_all(user_model.parent().expect("parent")).expect("mkdir ollama");
        fs::write(&user_model, b"PRECIOUS_USER_MODEL_WEIGHTS").expect("write model");

        let ollama_plist = fake_home.join("Library/LaunchAgents/com.ollama.test.plist");
        fs::create_dir_all(ollama_plist.parent().expect("parent")).expect("mkdir la");
        fs::write(&ollama_plist, b"ORIGINAL_OLLAMA_PLIST").expect("write orig plist");

        let tx = TransactionEngine::new(paths.backups_dir.clone(), paths.journal_file.clone());
        let diff = ConfigDiff::from_maps(
            ollama_plist.to_string_lossy().to_string(),
            "EXIS tuning",
            &BTreeMap::new(),
            &BTreeMap::new(),
        );
        tx.apply_atomic_with_health(&ollama_plist, b"EXIS_MODIFIED_PLIST", &diff, 0o644, || {
            Ok(())
        })
        .expect("apply tx");
        assert_eq!(
            fs::read(&ollama_plist).expect("read mod"),
            b"EXIS_MODIFIED_PLIST"
        );

        // Unconfirmed uninstall MUST fail closed
        assert!(apply_exis_uninstall(
            &paths,
            &fake_home,
            &UninstallRequest {
                confirmed: false,
                restore_exis_settings: true,
                remove_app_bundle: false,
            }
        )
        .is_err());

        // Plan reports transactions & protected user AI paths transparently
        let plan = plan_exis_uninstall(&paths, &fake_home);
        assert!(plan.has_restorable_transactions);
        assert!(plan
            .protected_user_ai_paths
            .iter()
            .any(|p| p.ends_with(".ollama")));

        // Apply confirmed uninstall (without removing real /Applications/EXIS.app!)
        let report = apply_exis_uninstall(
            &paths,
            &fake_home,
            &UninstallRequest {
                confirmed: true,
                restore_exis_settings: true,
                remove_app_bundle: false,
            },
        )
        .expect("uninstall");

        assert_eq!(report.restored_settings_count, 1);
        assert_eq!(
            fs::read(&ollama_plist).expect("restored plist"),
            b"ORIGINAL_OLLAMA_PLIST"
        );
        // Zero EXIS leftovers in fake_home!
        assert!(!paths.config_dir.exists());
        assert!(!paths.app_support_dir.exists());
        assert!(!paths.caches_dir.exists());
        assert!(!paths.logs_dir.exists());
        assert!(!paths.preferences_plist.exists());
        // User's AI model MUST remain 100% untouched!
        assert_eq!(
            fs::read(&user_model).expect("user model untouched"),
            b"PRECIOUS_USER_MODEL_WEIGHTS"
        );

        let _ = fs::remove_dir_all(&fake_home);
    }

    #[test]
    fn uninstall_launchctl_resync_planner_covers_ollama_plist_env_json_and_launch_agents() {
        let fake_home =
            std::env::temp_dir().join(format!("exis-uninst-sync-{}", std::process::id()));
        let _ = fs::remove_dir_all(&fake_home);
        assert!(
            !is_real_user_home(&fake_home),
            "temp home must never be treated as real host HOME"
        );
        let paths = ExisPaths::from_home(&fake_home);
        let agents_dir = fake_home.join("Library/LaunchAgents");
        fs::create_dir_all(&agents_dir).expect("mkdir agents");
        fs::create_dir_all(&paths.app_support_dir).expect("mkdir app_support");

        // 1. Valid XML Ollama plist with OLLAMA_KV_CACHE_TYPE=q8_0 before EXIS modified it
        let ollama_plist = agents_dir.join("com.ollama.serve.plist");
        let orig_ollama_xml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>Label</key><string>com.ollama.serve</string><key>EnvironmentVariables</key><dict><key>OLLAMA_KV_CACHE_TYPE</key><string>q8_0</string></dict></dict></plist>\n";
        let mod_ollama_xml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>Label</key><string>com.ollama.serve</string><key>EnvironmentVariables</key><dict><key>OLLAMA_KV_CACHE_TYPE</key><string>q4_0</string></dict></dict></plist>\n";
        fs::write(&ollama_plist, orig_ollama_xml).expect("write orig ollama plist");

        // 2. Verified non-Apple LaunchAgent plist toggled via launch-agents-state.json (pre_existed == false)
        let helper_plist = agents_dir.join("com.example.sync.plist");
        let helper_xml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>Label</key><string>com.example.sync</string><key>Program</key><string>/usr/bin/true</string></dict></plist>\n";
        fs::write(&helper_plist, helper_xml).expect("write helper plist");

        let tx = TransactionEngine::new(paths.backups_dir.clone(), paths.journal_file.clone());
        let ollama_diff = ConfigDiff::from_maps(
            ollama_plist.to_string_lossy().to_string(),
            "Ollama tuning",
            &BTreeMap::from([("OLLAMA_KV_CACHE_TYPE".into(), "q8_0".into())]),
            &BTreeMap::from([("OLLAMA_KV_CACHE_TYPE".into(), "q4_0".into())]),
        );
        tx.apply_atomic_with_health(
            &ollama_plist,
            mod_ollama_xml.as_bytes(),
            &ollama_diff,
            0o644,
            || Ok(()),
        )
        .expect("apply ollama tx");

        let state_file = paths.app_support_dir.join("launch-agents-state.json");
        let la_diff = ConfigDiff::from_maps(
            state_file.to_string_lossy().to_string(),
            "Disable sync agent",
            &BTreeMap::from([("com.example.sync".into(), "enabled".into())]),
            &BTreeMap::from([("com.example.sync".into(), "disabled".into())]),
        );
        tx.apply_atomic_with_health(
            &state_file,
            br#"{"com.example.sync":"disabled"}"#,
            &la_diff,
            0o600,
            || Ok(()),
        )
        .expect("apply launch agent tx");

        let restored = tx.restore_all_to_original().expect("restore all");
        assert_eq!(restored.len(), 2);
        assert!(
            !state_file.exists(),
            "launch-agents-state.json should be removed when pre_existed == false"
        );

        let plan = plan_uninstall_launchctl_resync(&fake_home, &restored);
        assert_eq!(
            plan.ollama_env.get("OLLAMA_KV_CACHE_TYPE"),
            Some(&Some("q8_0".to_string()))
        );
        assert_eq!(plan.ollama_env.get("OLLAMA_FLASH_ATTENTION"), Some(&None));
        assert_eq!(plan.launch_agent_actions.len(), 1);
        assert_eq!(plan.launch_agent_actions[0].label, "com.example.sync");
        assert!(plan.launch_agent_actions[0].enable);

        // 3. Also verify ollama-env.json removal plans unsetenv for all 5 OLLAMA_* keys
        let env_json = paths.app_support_dir.join("ollama-env.json");
        let env_diff = ConfigDiff::from_maps(
            env_json.to_string_lossy().to_string(),
            "Ollama session env",
            &BTreeMap::new(),
            &BTreeMap::from([("OLLAMA_FLASH_ATTENTION".into(), "1".into())]),
        );
        tx.apply_atomic_with_health(
            &env_json,
            br#"{"OLLAMA_FLASH_ATTENTION":"1"}"#,
            &env_diff,
            0o600,
            || Ok(()),
        )
        .expect("apply env json");
        let restored_env = tx.restore_all_to_original().expect("restore env");
        let env_plan = plan_uninstall_launchctl_resync(&fake_home, &restored_env);
        assert_eq!(env_plan.ollama_env.len(), OLLAMA_ENV_KEYS.len());
        assert!(env_plan.ollama_env.values().all(Option::is_none));

        let _ = fs::remove_dir_all(&fake_home);
    }
}
