use exis_core::{ConfigDiff, DiffEntry, LaunchAgentItem, TransactionEngine};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn current_uid_str() -> String {
    Command::new("/usr/bin/id")
        .arg("-u")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "501".into())
}

fn read_disabled_labels_from_str(raw: &str) -> BTreeSet<String> {
    let mut disabled = BTreeSet::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.ends_with("=> disabled") || trimmed.ends_with("=> true") {
            if let Some(first_q) = trimmed.find('"') {
                let rest = &trimmed[first_q + 1..];
                if let Some(end_q) = rest.find('"') {
                    disabled.insert(rest[..end_q].to_string());
                }
            }
        }
    }
    disabled
}

fn query_disabled_labels() -> BTreeSet<String> {
    let domain = format!("gui/{}", current_uid_str());
    Command::new("/bin/launchctl")
        .args(["print-disabled", &domain])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| read_disabled_labels_from_str(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default()
}

fn plistbuddy_read(plist: &Path, key: &str) -> Option<String> {
    let p = plist.to_string_lossy().to_string();
    let cmd = format!("Print :{key}");
    Command::new("/usr/libexec/PlistBuddy")
        .args(["-c", &cmd, &p])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Scans ONLY user-owned `~/Library/LaunchAgents/*.plist` (never touches SIP `/System/Library`).
pub fn list_user_launch_agents(home: &Path) -> Vec<LaunchAgentItem> {
    let dir = home.join("Library/LaunchAgents");
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let disabled_set = query_disabled_labels();
    let mut items = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("plist") {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.file_type().is_file() || meta.file_type().is_symlink() {
            continue;
        }
        let label = plistbuddy_read(&path, "Label").unwrap_or_else(|| {
            path.file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("unknown")
                .to_string()
        });
        let program = plistbuddy_read(&path, "Program")
            .or_else(|| plistbuddy_read(&path, "ProgramArguments:0"))
            .unwrap_or_default();
        let run_at_load = plistbuddy_read(&path, "RunAtLoad")
            .map(|v| v.eq_ignore_ascii_case("true") || v == "1")
            .unwrap_or(false);
        let plist_disabled = plistbuddy_read(&path, "Disabled")
            .map(|v| v.eq_ignore_ascii_case("true") || v == "1")
            .unwrap_or(false);
        let disabled = disabled_set.contains(&label) || plist_disabled;
        let is_exis = label == "com.mduhanfindikci.exis";

        items.push(LaunchAgentItem {
            label,
            plist_path: path.to_string_lossy().to_string(),
            program,
            run_at_load,
            disabled,
            is_exis,
        });
    }

    items.sort_by_key(|a| a.label.to_lowercase());
    items
}

/// Safely enables or disables a verified user LaunchAgent inside `~/Library/LaunchAgents`,
/// recording a reversible SHA-256 snapshot entry in EXIS's `TransactionEngine`.
pub fn toggle_user_launch_agent(
    home: &Path,
    plist_path_raw: &str,
    enable: bool,
    confirmed: bool,
    tx_engine: &TransactionEngine,
) -> Result<LaunchAgentItem, String> {
    if !confirmed {
        return Err("Başlangıç öğesini değiştirmek için açık kullanıcı onayı gereklidir.".into());
    }
    let agents_dir = fs::canonicalize(home.join("Library/LaunchAgents"))
        .map_err(|_| "~/Library/LaunchAgents dizini bulunamadı.".to_string())?;
    let target = PathBuf::from(plist_path_raw);
    let meta = fs::symlink_metadata(&target)
        .map_err(|_| "Seçilen LaunchAgent plist dosyası bulunamadı.".to_string())?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err("Güvenlik ihlali: sembolik bağ hedefleri reddedilir.".into());
    }
    let canonical =
        fs::canonicalize(&target).map_err(|e| format!("Plist yolu doğrulanamadı: {e}"))?;
    if !canonical.starts_with(&agents_dir)
        || canonical.extension().and_then(|e| e.to_str()) != Some("plist")
    {
        return Err(
            "Güvenlik ihlali: yalnızca ~/Library/LaunchAgents/*.plist dosyaları yönetilebilir."
                .into(),
        );
    }

    let label = plistbuddy_read(&canonical, "Label")
        .ok_or_else(|| "Plist içinde Label alanı okunamadı.".to_string())?;
    if label.starts_with("com.apple.") {
        return Err("Apple sistem servisleri bu ekrandan değiştirilemez.".into());
    }

    let domain = format!("gui/{}", current_uid_str());
    let service = format!("{domain}/{label}");
    let p_str = canonical.to_string_lossy().to_string();

    // Record auditable state change in TransactionEngine (keeping plist bytes unchanged while toggling launchctl domain)
    let state_file = tx_engine
        .backups_dir()
        .parent()
        .unwrap_or_else(|| tx_engine.backups_dir())
        .join("launch-agents-state.json");
    let mut old_map: BTreeMap<String, String> = fs::read_to_string(&state_file)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let mut new_map = old_map.clone();
    old_map
        .entry(label.clone())
        .or_insert_with(|| if enable { "disabled" } else { "enabled" }.into());
    new_map.insert(
        label.clone(),
        if enable { "enabled" } else { "disabled" }.into(),
    );
    let diff = ConfigDiff::from_maps(
        state_file.to_string_lossy().to_string(),
        format!(
            "Başlangıç öğesi {}: {}",
            if enable {
                "etkinleştirildi"
            } else {
                "kapatıldı"
            },
            label
        ),
        &old_map,
        &new_map,
    );
    let new_bytes =
        serde_json::to_vec_pretty(&new_map).map_err(|e| format!("Durum serileştirilemedi: {e}"))?;

    tx_engine.apply_atomic_with_health(&state_file, &new_bytes, &diff, 0o600, || {
        if enable {
            let _ = Command::new("/bin/launchctl")
                .args(["enable", &service])
                .output();
            let _ = Command::new("/bin/launchctl")
                .args(["bootstrap", &domain, &p_str])
                .output();
        } else {
            let _ = Command::new("/bin/launchctl")
                .args(["bootout", &domain, &p_str])
                .output();
            let _ = Command::new("/bin/launchctl")
                .args(["disable", &service])
                .output();
        }
        Ok(())
    })?;

    list_user_launch_agents(home)
        .into_iter()
        .find(|i| i.label == label)
        .ok_or_else(|| "Güncellenen LaunchAgent listelenemedi.".into())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchAgentSyncAction {
    pub label: String,
    pub plist_path: PathBuf,
    pub enable: bool,
}

fn is_valid_agent_state(val: &str) -> bool {
    matches!(val, "enabled" | "disabled")
}

fn read_state_map_safely(state_file: &Path) -> Option<BTreeMap<String, String>> {
    let meta = fs::symlink_metadata(state_file).ok()?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return None;
    }
    let raw = fs::read_to_string(state_file).ok()?;
    serde_json::from_str(&raw).ok()
}

/// Builds the desired LaunchAgent state map (`label -> "enabled" | "disabled"`) from an
/// optional restored `launch-agents-state.json` map plus the chronological `reverted_diff`
/// entries from reverted `TransactionEngine` transaction(s).
///
/// - Keys present in `restored_file_map` represent the exact target state at the restore point.
/// - Keys absent from `restored_file_map` (including when `launch-agents-state.json` was
///   removed because `pre_existed == false`, or when a label was first toggled in a later
///   reverted transaction) fall back to the earliest `old_value` in `reverted_diff`.
/// - Unknown state values are ignored fail-closed.
pub fn build_desired_launch_agent_states(
    restored_file_map: Option<&BTreeMap<String, String>>,
    reverted_diff: &[DiffEntry],
) -> BTreeMap<String, String> {
    let mut desired = BTreeMap::new();
    if let Some(map) = restored_file_map {
        for (label, state) in map {
            if is_valid_agent_state(state) {
                desired.insert(label.clone(), state.clone());
            }
        }
    }
    for entry in reverted_diff {
        if let Some(old_val) = entry.old_value.as_deref() {
            if is_valid_agent_state(old_val) {
                desired
                    .entry(entry.key.clone())
                    .or_insert_with(|| old_val.to_string());
            }
        }
    }
    desired
}

/// Pure-filesystem planner that maps `desired` (`label -> "enabled" | "disabled"`) to verified,
/// non-Apple `~/Library/LaunchAgents/*.plist` sync actions without mutating host `launchd`.
pub fn plan_launch_agent_sync_actions(
    home: &Path,
    desired: &BTreeMap<String, String>,
) -> Vec<LaunchAgentSyncAction> {
    if desired.is_empty() {
        return Vec::new();
    }
    let Ok(agents_dir) = fs::canonicalize(home.join("Library/LaunchAgents")) else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(&agents_dir) else {
        return Vec::new();
    };

    let mut plist_paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    plist_paths.sort();

    let mut planned: BTreeMap<String, LaunchAgentSyncAction> = BTreeMap::new();
    for path in plist_paths {
        if path.extension().and_then(|e| e.to_str()) != Some("plist") {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.file_type().is_file() {
            continue;
        }
        let Ok(canonical) = fs::canonicalize(&path) else {
            continue;
        };
        if !canonical.starts_with(&agents_dir)
            || canonical.extension().and_then(|e| e.to_str()) != Some("plist")
        {
            continue;
        }
        let Some(label) = plistbuddy_read(&canonical, "Label") else {
            continue;
        };
        if label.starts_with("com.apple.") {
            continue;
        }
        let enable = match desired.get(&label).map(String::as_str) {
            Some("enabled") => true,
            Some("disabled") => false,
            _ => continue,
        };
        planned
            .entry(label.clone())
            .or_insert(LaunchAgentSyncAction {
                label,
                plist_path: canonical,
                enable,
            });
    }

    planned.into_values().collect()
}

/// Pure-filesystem planner combining an optional restored `launch-agents-state.json` file with
/// `reverted_diff` into verified, non-Apple `~/Library/LaunchAgents/*.plist` sync actions.
pub fn plan_launch_agent_sync_from_file(
    home: &Path,
    state_file: &Path,
    reverted_diff: &[DiffEntry],
) -> Vec<LaunchAgentSyncAction> {
    let restored_map = read_state_map_safely(state_file);
    let desired = build_desired_launch_agent_states(restored_map.as_ref(), reverted_diff);
    plan_launch_agent_sync_actions(home, &desired)
}

/// Executes pre-planned LaunchAgent actions via SIP absolute `/bin/launchctl`.
pub fn apply_launch_agent_sync_actions(actions: &[LaunchAgentSyncAction]) -> usize {
    if actions.is_empty() {
        return 0;
    }
    let domain = format!("gui/{}", current_uid_str());
    for action in actions {
        let service = format!("{domain}/{}", action.label);
        let plist_str = action.plist_path.to_string_lossy().to_string();
        if action.enable {
            let _ = Command::new("/bin/launchctl")
                .args(["enable", &service])
                .output();
            let _ = Command::new("/bin/launchctl")
                .args(["bootstrap", &domain, &plist_str])
                .output();
        } else {
            let _ = Command::new("/bin/launchctl")
                .args(["bootout", &domain, &plist_str])
                .output();
            let _ = Command::new("/bin/launchctl")
                .args(["disable", &service])
                .output();
        }
    }
    actions.len()
}

/// Safely re-applies `launchctl enable/bootstrap` or `bootout/disable` ONLY for verified,
/// non-Apple `~/Library/LaunchAgents/*.plist` entries matching `desired`.
pub fn sync_launch_agents_from_state_map(home: &Path, desired: &BTreeMap<String, String>) -> usize {
    let actions = plan_launch_agent_sync_actions(home, desired);
    apply_launch_agent_sync_actions(&actions)
}

/// Safely resyncs `launchctl` after `TransactionEngine` restores `launch-agents-state.json`,
/// including when `launch-agents-state.json` was removed because `pre_existed == false`
/// (recovering pre-transaction desired states from `reverted_diff`).
pub fn sync_launch_agents_from_file(
    home: &Path,
    state_file: &Path,
    reverted_diff: &[DiffEntry],
) -> usize {
    let actions = plan_launch_agent_sync_from_file(home, state_file, reverted_diff);
    apply_launch_agent_sync_actions(&actions)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_xml_plist(path: &Path, label: &str, program: Option<&str>) {
        let prog_block = match program {
            Some(p) => format!("<key>Program</key><string>{p}</string>"),
            None => String::new(),
        };
        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>Label</key><string>{label}</string>{prog_block}</dict></plist>\n"
        );
        fs::write(path, xml).expect("write xml plist");
    }

    #[test]
    fn disabled_parser_recognizes_both_launchctl_formats() {
        let sample = r#"disabled services = {
    "com.example.updater" => disabled
    "com.other.helper" => true
    "com.active.app" => enabled
}"#;
        let set = read_disabled_labels_from_str(sample);
        assert!(set.contains("com.example.updater"));
        assert!(set.contains("com.other.helper"));
        assert!(!set.contains("com.active.app"));
    }

    #[test]
    fn toggle_rejects_unconfirmed_and_outside_launch_agents_dir() {
        let fake_home = std::env::temp_dir().join(format!("exis-la-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&fake_home);
        fs::create_dir_all(fake_home.join("Library/LaunchAgents")).expect("mkdir");
        let engine =
            TransactionEngine::new(fake_home.join("backups"), fake_home.join("journal.jsonl"));

        assert!(toggle_user_launch_agent(&fake_home, "/etc/hosts", false, false, &engine).is_err());
        assert!(toggle_user_launch_agent(&fake_home, "/etc/hosts", false, true, &engine).is_err());

        let _ = fs::remove_dir_all(&fake_home);
    }

    #[test]
    fn rollback_planner_handles_removed_state_file_and_stacked_diffs() {
        let fake_home = std::env::temp_dir().join(format!("exis-la-plan-{}", std::process::id()));
        let _ = fs::remove_dir_all(&fake_home);
        let agents_dir = fake_home.join("Library/LaunchAgents");
        fs::create_dir_all(&agents_dir).expect("mkdir");

        let foo_plist = agents_dir.join("com.example.foo.plist");
        let bar_plist = agents_dir.join("com.example.bar.plist");
        let apple_plist = agents_dir.join("com.apple.system.plist");
        write_xml_plist(&foo_plist, "com.example.foo", Some("/usr/bin/true"));
        write_xml_plist(&bar_plist, "com.example.bar", None);
        write_xml_plist(&apple_plist, "com.apple.system", Some("/usr/bin/true"));

        // Symlink inside LaunchAgents pointing outside MUST be ignored fail-closed
        #[cfg(unix)]
        {
            let outside = fake_home.join("outside.plist");
            write_xml_plist(&outside, "com.example.symlink", Some("/usr/bin/true"));
            std::os::unix::fs::symlink(&outside, agents_dir.join("com.example.symlink.plist"))
                .expect("symlink");
        }

        // 1. Removed state file (pre_existed == false): recover earliest old_value from reverted_diff
        let missing_state_file = fake_home.join("launch-agents-state.json");
        let reverted_diff = vec![
            DiffEntry {
                key: "com.example.foo".into(),
                old_value: Some("enabled".into()),
                new_value: Some("disabled".into()),
            },
            DiffEntry {
                key: "com.example.foo".into(),
                old_value: Some("disabled".into()),
                new_value: Some("enabled".into()),
            },
            DiffEntry {
                key: "com.example.bar".into(),
                old_value: Some("disabled".into()),
                new_value: Some("enabled".into()),
            },
            DiffEntry {
                key: "com.apple.system".into(),
                old_value: Some("enabled".into()),
                new_value: Some("disabled".into()),
            },
            DiffEntry {
                key: "com.example.symlink".into(),
                old_value: Some("enabled".into()),
                new_value: Some("disabled".into()),
            },
            DiffEntry {
                key: "com.example.invalid".into(),
                old_value: Some("restart".into()),
                new_value: Some("disabled".into()),
            },
        ];

        let actions =
            plan_launch_agent_sync_from_file(&fake_home, &missing_state_file, &reverted_diff);
        assert_eq!(actions.len(), 2);
        assert_eq!(actions[0].label, "com.example.bar");
        assert!(!actions[0].enable);
        assert_eq!(actions[1].label, "com.example.foo");
        assert!(actions[1].enable);

        // 2. Existing restored state file takes precedence for keys it contains while still
        // recovering newly-toggled keys from reverted_diff
        fs::write(&missing_state_file, r#"{"com.example.foo":"disabled"}"#).expect("write state");
        let partial_diff = vec![DiffEntry {
            key: "com.example.bar".into(),
            old_value: Some("enabled".into()),
            new_value: Some("disabled".into()),
        }];
        let partial_actions =
            plan_launch_agent_sync_from_file(&fake_home, &missing_state_file, &partial_diff);
        assert_eq!(partial_actions.len(), 2);
        assert_eq!(partial_actions[0].label, "com.example.bar");
        assert!(partial_actions[0].enable);
        assert_eq!(partial_actions[1].label, "com.example.foo");
        assert!(!partial_actions[1].enable);

        // 3. Missing Program leaves empty string so UI localizes cleanly in TR/EN
        let listed = list_user_launch_agents(&fake_home);
        let bar_item = listed
            .iter()
            .find(|i| i.label == "com.example.bar")
            .expect("bar listed");
        assert!(
            bar_item.program.is_empty(),
            "missing Program/ProgramArguments must leave empty string"
        );

        let _ = fs::remove_dir_all(&fake_home);
    }
}
