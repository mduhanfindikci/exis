use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static TX_SEQ: AtomicU64 = AtomicU64::new(0);

fn next_seq() -> u64 {
    TX_SEQ.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffEntry {
    pub key: String,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigDiff {
    pub target_path: String,
    pub summary: String,
    pub entries: Vec<DiffEntry>,
}

impl ConfigDiff {
    pub fn from_maps(
        target_path: impl Into<String>,
        summary: impl Into<String>,
        old_map: &BTreeMap<String, String>,
        new_map: &BTreeMap<String, String>,
    ) -> Self {
        let mut keys: Vec<&String> = old_map.keys().chain(new_map.keys()).collect();
        keys.sort();
        keys.dedup();
        let mut entries = Vec::new();
        for k in keys {
            let ov = old_map.get(k).cloned();
            let nv = new_map.get(k).cloned();
            if ov != nv {
                entries.push(DiffEntry {
                    key: k.clone(),
                    old_value: ov,
                    new_value: nv,
                });
            }
        }
        Self {
            target_path: target_path.into(),
            summary: summary.into(),
            entries,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransactionStatus {
    Applied,
    RolledBackHealthFail,
    RestoredByUser,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntry {
    pub tx_id: String,
    pub timestamp_epoch: u64,
    pub target_path: String,
    pub summary: String,
    pub pre_existed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_mode: Option<u32>,
    pub pre_sha256: Option<String>,
    pub post_sha256: String,
    pub backup_file: Option<String>,
    pub diff: Vec<DiffEntry>,
    pub status: TransactionStatus,
    pub note: Option<String>,
}

/// 100% reversible transactional configuration writer:
/// - `0700` backup directory
/// - SHA-256 snapshot before every mutation
/// - Atomic temp write (`O_CREAT|O_EXCL`) + `sync_all()` + `fs::rename()`
/// - Automatic rollback when post-apply health check fails
/// - Append-only `journal.jsonl` supporting Undo Last, Restore Point, and Restore All to Original.
pub struct TransactionEngine {
    backups_dir: PathBuf,
    journal_path: PathBuf,
}

impl TransactionEngine {
    pub fn new(backups_dir: PathBuf, journal_path: PathBuf) -> Self {
        Self {
            backups_dir,
            journal_path,
        }
    }

    pub fn backups_dir(&self) -> &Path {
        &self.backups_dir
    }

    pub fn journal_path(&self) -> &Path {
        &self.journal_path
    }

    fn ensure_private_dirs(&self) -> Result<(), String> {
        fs::create_dir_all(&self.backups_dir)
            .map_err(|e| format!("Yedek dizini oluşturulamadı: {e}"))?;
        if let Some(parent) = self.journal_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Günlük dizini oluşturulamadı: {e}"))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt as _;
                let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
            }
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let _ = fs::set_permissions(&self.backups_dir, fs::Permissions::from_mode(0o700));
        }
        Ok(())
    }

    pub fn list_entries(&self) -> Result<Vec<JournalEntry>, String> {
        if !self.journal_path.exists() {
            return Ok(Vec::new());
        }
        let raw = fs::read_to_string(&self.journal_path)
            .map_err(|e| format!("journal.jsonl okunamadı: {e}"))?;
        let mut entries = Vec::new();
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(item) = serde_json::from_str::<JournalEntry>(trimmed) {
                entries.push(item);
            }
        }
        Ok(entries)
    }

    fn append_entry(&self, entry: &JournalEntry) -> Result<(), String> {
        self.ensure_private_dirs()?;
        let line = serde_json::to_string(entry)
            .map_err(|e| format!("Günlük kaydı serileştirilemedi: {e}"))?;
        let mut opts = OpenOptions::new();
        opts.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            opts.mode(0o600);
        }
        let mut f = opts
            .open(&self.journal_path)
            .map_err(|e| format!("journal.jsonl açılamadı: {e}"))?;
        writeln!(f, "{line}")
            .and_then(|_| f.sync_all())
            .map_err(|e| format!("journal.jsonl yazılamadı: {e}"))?;
        Ok(())
    }

    /// Applies `new_bytes` to `target` atomically after creating a SHA-256 verified snapshot,
    /// then runs `health_check`. If `health_check` fails, automatically restores the snapshot.
    pub fn apply_atomic_with_health<F>(
        &self,
        target: &Path,
        new_bytes: &[u8],
        diff: &ConfigDiff,
        file_mode: u32,
        health_check: F,
    ) -> Result<JournalEntry, String>
    where
        F: FnOnce() -> Result<(), String>,
    {
        self.ensure_private_dirs()?;
        reject_symlink(target)?;

        let ts = now_epoch_secs();
        let seq = next_seq();
        let tx_id = format!(
            "tx-{ts}-{}-{seq}-{}",
            std::process::id(),
            short_hash(new_bytes)
        );
        let post_sha256 = sha256_hex(new_bytes);

        let (pre_existed, pre_mode, pre_bytes, pre_sha256, backup_file) = if target.exists() {
            let mode = read_unix_mode(target);
            let old = fs::read(target).map_err(|e| format!("Hedef dosya okunamadı: {e}"))?;
            let hash = sha256_hex(&old);
            let backup_path = self
                .backups_dir
                .join(format!("{tx_id}-{}.bak", &hash[..12]));
            atomic_write_file(&backup_path, &old, 0o600)?;
            (
                true,
                mode,
                Some(old),
                Some(hash),
                Some(backup_path.to_string_lossy().to_string()),
            )
        } else {
            (false, None, None, None, None)
        };

        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Hedef klasör oluşturulamadı: {e}"))?;
        }
        atomic_write_file(target, new_bytes, file_mode)?;

        match health_check() {
            Ok(()) => {
                let entry = JournalEntry {
                    tx_id,
                    timestamp_epoch: ts,
                    target_path: target.to_string_lossy().to_string(),
                    summary: diff.summary.clone(),
                    pre_existed,
                    pre_mode,
                    pre_sha256,
                    post_sha256,
                    backup_file,
                    diff: diff.entries.clone(),
                    status: TransactionStatus::Applied,
                    note: None,
                };
                self.append_entry(&entry)?;
                Ok(entry)
            }
            Err(health_err) => {
                // Automatic rollback!
                let rb_mode = pre_mode.unwrap_or(file_mode);
                let rb_result = if let Some(ref old) = pre_bytes {
                    atomic_write_file(target, old, rb_mode)
                } else {
                    fs::remove_file(target)
                        .map_err(|e| format!("Yeni dosya geri alınırken silinemedi: {e}"))
                };
                let note = match rb_result {
                    Ok(()) => {
                        format!("Sağlık kontrolü başarısız, otomatik geri alındı: {health_err}")
                    }
                    Err(rb_err) => {
                        format!(
                            "Sağlık kontrolü başarısız ({health_err}); geri alma hatası: {rb_err}"
                        )
                    }
                };
                let entry = JournalEntry {
                    tx_id,
                    timestamp_epoch: ts,
                    target_path: target.to_string_lossy().to_string(),
                    summary: diff.summary.clone(),
                    pre_existed,
                    pre_mode,
                    pre_sha256,
                    post_sha256,
                    backup_file,
                    diff: diff.entries.clone(),
                    status: TransactionStatus::RolledBackHealthFail,
                    note: Some(note.clone()),
                };
                let _ = self.append_entry(&entry);
                Err(note)
            }
        }
    }

    /// Returns ONLY currently active (un-reverted) `Applied` transactions in chronological order.
    /// Once `undo_last`, `restore_to`, or `restore_all_to_original` reverts an entry, it is no longer active.
    pub fn active_applied_entries(&self) -> Result<Vec<JournalEntry>, String> {
        let entries = self.list_entries()?;
        let mut active: Vec<JournalEntry> = Vec::new();
        for entry in entries {
            match entry.status {
                TransactionStatus::Applied => {
                    active.push(entry);
                }
                TransactionStatus::RestoredByUser => {
                    let note = entry.note.as_deref().unwrap_or("");
                    if note.starts_with("restored_all=") {
                        active.retain(|a| a.target_path != entry.target_path);
                    } else if let Some(tx_id) = note.strip_prefix("restored_from=") {
                        if let Some(pos) = active
                            .iter()
                            .position(|a| a.tx_id == tx_id && a.target_path == entry.target_path)
                        {
                            // Remove `tx_id` and any subsequent mutations on the same target file.
                            let mut idx = 0usize;
                            active.retain(|a| {
                                let keep = idx < pos || a.target_path != entry.target_path;
                                idx += 1;
                                keep
                            });
                        }
                    }
                }
                TransactionStatus::RolledBackHealthFail => {}
            }
        }
        Ok(active)
    }

    /// Rewrites `journal.jsonl` atomically keeping only active un-reverted entries (if any),
    /// removing already-reverted historical lines cleanly.
    pub fn prune_reverted_history(&self) -> Result<usize, String> {
        let all = self.list_entries()?;
        let active = self.active_applied_entries()?;
        let removed = all.len().saturating_sub(active.len());
        if removed == 0 {
            return Ok(0);
        }
        self.ensure_private_dirs()?;
        let mut buf = String::new();
        for item in &active {
            let line = serde_json::to_string(item)
                .map_err(|e| format!("Günlük kaydı serileştirilemedi: {e}"))?;
            buf.push_str(&line);
            buf.push('\n');
        }
        atomic_write_file(&self.journal_path, buf.as_bytes(), 0o600)?;
        Ok(removed)
    }

    /// Reverts the most recent active (un-reverted) `Applied` transaction.
    pub fn undo_last(&self) -> Result<JournalEntry, String> {
        let active = self.active_applied_entries()?;
        let last = active.last().ok_or_else(|| {
            "Tüm ayarlar zaten ilk halinde; geri alınacak değişiklik yok.".to_string()
        })?;
        self.restore_entry(last, "Son değişiklik geri alındı", false, last.diff.clone())
    }

    /// Reverts a specific active transaction ID back to its pre-transaction SHA-256 verified snapshot.
    pub fn restore_to(&self, tx_id: &str) -> Result<JournalEntry, String> {
        let active = self.active_applied_entries()?;
        let pos = active
            .iter()
            .position(|e| e.tx_id == tx_id)
            .ok_or_else(|| format!("Aktif işlem kaydı bulunamadı: {tx_id}"))?;
        let target = &active[pos];
        let reverted_diff: Vec<DiffEntry> = active[pos..]
            .iter()
            .filter(|e| e.target_path == target.target_path)
            .flat_map(|e| e.diff.iter().cloned())
            .collect();
        self.restore_entry(
            target,
            &format!("Önceki duruma dönüldü ({tx_id})"),
            false,
            reverted_diff,
        )
    }

    /// Reverts every active EXIS-modified file back to its earliest pre-EXIS snapshot!
    pub fn restore_all_to_original(&self) -> Result<Vec<JournalEntry>, String> {
        let active = self.active_applied_entries()?;
        if active.is_empty() {
            return Ok(Vec::new());
        }
        let mut earliest_by_target: BTreeMap<String, JournalEntry> = BTreeMap::new();
        for entry in &active {
            earliest_by_target
                .entry(entry.target_path.clone())
                .or_insert_with(|| entry.clone());
        }
        let mut restored = Vec::new();
        for entry in earliest_by_target.values() {
            let reverted_diff: Vec<DiffEntry> = active
                .iter()
                .filter(|e| e.target_path == entry.target_path)
                .flat_map(|e| e.diff.iter().cloned())
                .collect();
            restored.push(self.restore_entry(
                entry,
                "EXIS'in dokunduğu tüm ayarlar orijinal haline döndürüldü",
                true,
                reverted_diff,
            )?);
        }
        Ok(restored)
    }

    fn restore_entry(
        &self,
        entry: &JournalEntry,
        reason: &str,
        is_restore_all: bool,
        reverted_diff: Vec<DiffEntry>,
    ) -> Result<JournalEntry, String> {
        let target = PathBuf::from(&entry.target_path);
        reject_symlink(&target)?;
        let current_mode = read_unix_mode(&target);

        let post_sha = if entry.pre_existed {
            let bak_path = entry
                .backup_file
                .as_deref()
                .ok_or_else(|| "Yedek dosya yolu eksik.".to_string())?;
            let bak = Path::new(bak_path);
            reject_symlink(bak)?;
            let data = fs::read(bak).map_err(|e| format!("Yedek dosyası okunamadı: {e}"))?;
            let actual_hash = sha256_hex(&data);
            if let Some(ref expected) = entry.pre_sha256 {
                if &actual_hash != expected {
                    return Err(format!(
                        "SHA-256 bütünlük doğrulaması başarısız (beklenen: {expected}, bulunan: {actual_hash})."
                    ));
                }
            }
            let restore_mode = resolve_restore_mode(&target, entry.pre_mode);
            atomic_write_file(&target, &data, restore_mode)?;
            actual_hash
        } else {
            if target.exists() {
                fs::remove_file(&target)
                    .map_err(|e| format!("Orijinalde olmayan dosya kaldırılamadı: {e}"))?;
            }
            sha256_hex(b"")
        };

        let ts = now_epoch_secs();
        let restore_seq = next_seq();
        let note_tag = if is_restore_all {
            format!("restored_all={}", entry.tx_id)
        } else {
            format!("restored_from={}", entry.tx_id)
        };
        let record = JournalEntry {
            tx_id: format!("restore-{ts}-{restore_seq}-{}", entry.tx_id),
            timestamp_epoch: ts,
            target_path: entry.target_path.clone(),
            summary: reason.to_string(),
            pre_existed: true,
            pre_mode: current_mode,
            pre_sha256: Some(entry.post_sha256.clone()),
            post_sha256: post_sha,
            backup_file: entry.backup_file.clone(),
            diff: reverted_diff,
            status: TransactionStatus::RestoredByUser,
            note: Some(note_tag),
        };
        self.append_entry(&record)?;
        Ok(record)
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn short_hash(bytes: &[u8]) -> String {
    let full = sha256_hex(bytes);
    full[..8].to_string()
}

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn reject_symlink(path: &Path) -> Result<(), String> {
    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() {
            return Err(format!(
                "Güvenlik ihlali: sembolik bağ hedefi reddedildi: {}",
                path.display()
            ));
        }
    }
    Ok(())
}

#[cfg(unix)]
fn read_unix_mode(path: &Path) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt as _;
    let meta = fs::symlink_metadata(path).ok()?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return None;
    }
    let mode = meta.permissions().mode() & 0o777;
    if mode == 0 {
        None
    } else {
        Some(mode)
    }
}

#[cfg(not(unix))]
fn read_unix_mode(_path: &Path) -> Option<u32> {
    None
}

fn is_sensitive_json_target(target: &Path) -> bool {
    let file_name = target.file_name().and_then(|n| n.to_str()).unwrap_or("");
    matches!(file_name, "ollama-env.json" | "launch-agents-state.json")
        || target.extension().and_then(|e| e.to_str()) == Some("json")
}

fn resolve_restore_mode(target: &Path, recorded_pre_mode: Option<u32>) -> u32 {
    if let Some(m) = recorded_pre_mode.map(|m| m & 0o777).filter(|&m| m != 0) {
        return m;
    }
    if is_sensitive_json_target(target) {
        return 0o600;
    }
    read_unix_mode(target).unwrap_or(0o644)
}

fn atomic_write_file(target: &Path, bytes: &[u8], mode: u32) -> Result<(), String> {
    let mode = mode & 0o777;
    let mut tmp_os = target.as_os_str().to_os_string();
    tmp_os.push(format!(
        ".exis-tmp.{}.{}.{}",
        std::process::id(),
        now_epoch_secs(),
        next_seq()
    ));
    let tmp = PathBuf::from(tmp_os);

    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        opts.mode(mode);
    }
    let mut f = opts
        .open(&tmp)
        .map_err(|e| format!("Geçici dosya açılamadı: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        if let Err(e) = f.set_permissions(fs::Permissions::from_mode(mode)) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Geçici dosya izinleri ayarlanamadı: {e}"));
        }
    }
    if let Err(e) = f.write_all(bytes).and_then(|_| f.sync_all()) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Atomik yazma başarısız: {e}"));
    }
    drop(f);
    fs::rename(&tmp, target).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Atomik yeniden adlandırma başarısız: {e}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transaction_engine_backs_up_verifies_sha256_rolls_back_and_restores_all() {
        let root = std::env::temp_dir().join(format!("exis-tx-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let backups = root.join("backups");
        let journal = root.join("journal.jsonl");
        let target = root.join("ollama.plist");
        fs::create_dir_all(&root).expect("mkdir");
        fs::write(&target, b"ORIGINAL_PLIST_V0").expect("write v0");

        let engine = TransactionEngine::new(backups.clone(), journal.clone());

        // 1. Successful atomic mutation v0 -> v1
        let mut old_m = BTreeMap::new();
        old_m.insert("OLLAMA_KV_CACHE_TYPE".into(), "f16".into());
        let mut new_m = BTreeMap::new();
        new_m.insert("OLLAMA_KV_CACHE_TYPE".into(), "q8_0".into());
        let diff1 = ConfigDiff::from_maps(
            target.to_string_lossy().to_string(),
            "KV cache f16 -> q8_0",
            &old_m,
            &new_m,
        );
        assert_eq!(diff1.entries.len(), 1);

        let tx1 = engine
            .apply_atomic_with_health(&target, b"PLIST_V1_Q8", &diff1, 0o644, || Ok(()))
            .expect("apply v1");
        assert_eq!(fs::read(&target).expect("read v1"), b"PLIST_V1_Q8");
        assert_eq!(tx1.status, TransactionStatus::Applied);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = fs::metadata(&backups).expect("meta").permissions().mode() & 0o777;
            assert_eq!(mode, 0o700, "backups dir must be 0700");
        }

        // 2. Failed health check v1 -> v2 MUST auto-rollback to v1!
        let diff2 = ConfigDiff {
            target_path: target.to_string_lossy().to_string(),
            summary: "Bad config test".into(),
            entries: vec![],
        };
        let err = engine
            .apply_atomic_with_health(&target, b"BROKEN_V2", &diff2, 0o644, || {
                Err("Ollama health timeout".into())
            })
            .expect_err("must rollback");
        assert!(err.contains("otomatik geri alındı"));
        assert_eq!(
            fs::read(&target).expect("read after auto rollback"),
            b"PLIST_V1_Q8"
        );

        // 3. Second valid edit v1 -> v3, then restore_all_to_original brings back ORIGINAL_PLIST_V0!
        let _tx3 = engine
            .apply_atomic_with_health(&target, b"PLIST_V3_Q4", &diff2, 0o644, || Ok(()))
            .expect("apply v3");
        assert_eq!(fs::read(&target).expect("read v3"), b"PLIST_V3_Q4");

        // Undo last reverts v3 -> v1 and pops v3 from active stack!
        assert_eq!(engine.active_applied_entries().expect("active").len(), 2);
        engine.undo_last().expect("undo last");
        assert_eq!(fs::read(&target).expect("after undo"), b"PLIST_V1_Q8");
        assert_eq!(engine.active_applied_entries().expect("active").len(), 1);

        // Restore all reverts all the way to ORIGINAL_PLIST_V0 and empties active stack!
        let restored = engine.restore_all_to_original().expect("restore all");
        assert_eq!(restored.len(), 1);
        assert_eq!(
            fs::read(&target).expect("after restore all"),
            b"ORIGINAL_PLIST_V0"
        );
        assert!(engine.active_applied_entries().expect("active").is_empty());

        // Calling undo again when already at original state returns clean error
        assert!(engine.undo_last().is_err());

        // Pruning reverted archive leaves journal clean and empty
        let pruned = engine.prune_reverted_history().expect("prune");
        assert!(pruned >= 4);
        assert!(engine.list_entries().expect("entries").is_empty());

        // 4. Symlink target is rejected fail-closed
        #[cfg(unix)]
        {
            let link = root.join("link.plist");
            std::os::unix::fs::symlink(&target, &link).expect("symlink");
            assert!(engine
                .apply_atomic_with_health(&link, b"X", &diff2, 0o644, || Ok(()))
                .is_err());
        }

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rapid_same_second_transactions_never_collide() {
        use std::collections::BTreeSet;

        let root = std::env::temp_dir().join(format!(
            "exis-tx-rapid-{}-{}",
            std::process::id(),
            next_seq()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("mkdir");
        let target = root.join("launch-agents-state.json");
        let engine = TransactionEngine::new(root.join("backups"), root.join("journal.jsonl"));

        let mut tx_ids = BTreeSet::new();
        let mut backup_paths = BTreeSet::new();

        let mut tx_ids_vec = Vec::new();
        for i in 0..12usize {
            let payload = if i % 2 == 0 {
                br#"{"com.example.a":"disabled"}"#.to_vec()
            } else {
                br#"{"com.example.a":"enabled"}"#.to_vec()
            };
            let diff = ConfigDiff {
                target_path: target.to_string_lossy().to_string(),
                summary: format!("rapid toggle #{i}"),
                entries: vec![DiffEntry {
                    key: "com.example.a".into(),
                    old_value: Some(if i % 2 == 0 { "enabled" } else { "disabled" }.into()),
                    new_value: Some(if i % 2 == 0 { "disabled" } else { "enabled" }.into()),
                }],
            };
            let entry = engine
                .apply_atomic_with_health(&target, &payload, &diff, 0o600, || Ok(()))
                .expect("rapid same-second tx must not collide");
            assert!(
                tx_ids.insert(entry.tx_id.clone()),
                "tx_id must be unique even for identical same-second payloads"
            );
            tx_ids_vec.push(entry.tx_id.clone());
            if let Some(bak) = entry.backup_file {
                assert!(Path::new(&bak).exists(), "backup file must exist");
                assert!(
                    backup_paths.insert(bak),
                    "backup filename must be unique across rapid same-second writes"
                );
            }
        }

        // Health-check rollback in the same second must also succeed without EEXIST
        let fail_diff = ConfigDiff {
            target_path: target.to_string_lossy().to_string(),
            summary: "health fail".into(),
            entries: vec![],
        };
        assert!(engine
            .apply_atomic_with_health(&target, b"{}", &fail_diff, 0o600, || {
                Err("simulated health failure".into())
            })
            .is_err());
        assert_eq!(
            fs::read(&target).expect("read after rollback"),
            br#"{"com.example.a":"enabled"}"#
        );

        // restore_to an intermediate tx collects reverted diffs for tx[9..12] (3 entries)
        let mid_restore = engine.restore_to(&tx_ids_vec[9]).expect("restore_to #9");
        assert_eq!(mid_restore.diff.len(), 3);
        assert_eq!(engine.active_applied_entries().expect("active").len(), 9);

        let restored = engine.restore_all_to_original().expect("restore all");
        assert_eq!(restored.len(), 1);
        assert_eq!(restored[0].diff.len(), 9);
        assert!(!target.exists(), "file created by tx0 must be removed");

        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn restore_preserves_0o600_and_pre_existing_unix_permissions() {
        use std::os::unix::fs::PermissionsExt as _;

        let root = std::env::temp_dir().join(format!(
            "exis-tx-perms-{}-{}",
            std::process::id(),
            next_seq()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("mkdir");
        let engine = TransactionEngine::new(root.join("backups"), root.join("journal.jsonl"));

        // 1. Pre-existing 0o600 ollama-env.json stays 0o600 after undo_last
        let env_json = root.join("ollama-env.json");
        fs::write(&env_json, br#"{"OLLAMA_KV_CACHE_TYPE":"f16"}"#).expect("write env");
        fs::set_permissions(&env_json, fs::Permissions::from_mode(0o600)).expect("chmod 0600");

        let diff = ConfigDiff {
            target_path: env_json.to_string_lossy().to_string(),
            summary: "update ollama env".into(),
            entries: vec![DiffEntry {
                key: "OLLAMA_KV_CACHE_TYPE".into(),
                old_value: Some("f16".into()),
                new_value: Some("q8_0".into()),
            }],
        };
        let tx = engine
            .apply_atomic_with_health(
                &env_json,
                br#"{"OLLAMA_KV_CACHE_TYPE":"q8_0"}"#,
                &diff,
                0o600,
                || Ok(()),
            )
            .expect("apply env");
        assert_eq!(tx.pre_mode, Some(0o600));

        engine.undo_last().expect("undo env");
        let restored_mode = fs::metadata(&env_json).expect("meta").permissions().mode() & 0o777;
        assert_eq!(
            restored_mode, 0o600,
            "restored ollama-env.json must preserve 0o600 mode"
        );

        // 2. Non-JSON file with custom pre-existing 0o640 preserves 0o640 even if tx used 0o644
        let custom_file = root.join("custom.plist");
        fs::write(&custom_file, b"V0").expect("write custom");
        fs::set_permissions(&custom_file, fs::Permissions::from_mode(0o640)).expect("chmod 0640");
        let custom_diff = ConfigDiff {
            target_path: custom_file.to_string_lossy().to_string(),
            summary: "update custom".into(),
            entries: vec![],
        };
        engine
            .apply_atomic_with_health(&custom_file, b"V1", &custom_diff, 0o644, || Ok(()))
            .expect("apply custom");
        engine.undo_last().expect("undo custom");
        let custom_mode = fs::metadata(&custom_file)
            .expect("meta")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(
            custom_mode, 0o640,
            "restored file must preserve recorded pre-existing Unix mode"
        );

        // 3. Legacy v2.6.0 journal entry (no `pre_mode` field) defaults to 0o600 for launch-agents-state.json
        let state_json = root.join("launch-agents-state.json");
        let bak_file = root.join("backups").join("legacy.bak");
        let old_bytes = br#"{"com.example.foo":"disabled"}"#;
        fs::write(&bak_file, old_bytes).expect("write legacy bak");
        fs::write(&state_json, br#"{"com.example.foo":"enabled"}"#).expect("write state");
        fs::set_permissions(&state_json, fs::Permissions::from_mode(0o644)).expect("chmod 0644");

        let legacy_json = serde_json::json!({
            "tx_id": "tx-legacy-1",
            "timestamp_epoch": 1700000000u64,
            "target_path": state_json.to_string_lossy().to_string(),
            "summary": "legacy entry",
            "pre_existed": true,
            "pre_sha256": sha256_hex(old_bytes),
            "post_sha256": sha256_hex(br#"{"com.example.foo":"enabled"}"#),
            "backup_file": bak_file.to_string_lossy().to_string(),
            "diff": [],
            "status": "applied",
            "note": null
        });
        let legacy_engine =
            TransactionEngine::new(root.join("backups"), root.join("legacy-journal.jsonl"));
        fs::write(legacy_engine.journal_path(), format!("{}\n", legacy_json))
            .expect("write legacy journal");

        let rec = legacy_engine.undo_last().expect("undo legacy");
        assert_eq!(rec.target_path, state_json.to_string_lossy());
        let state_mode = fs::metadata(&state_json)
            .expect("meta")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(
            state_mode, 0o600,
            "legacy sensitive JSON entry without pre_mode must default to 0o600"
        );

        let _ = fs::remove_dir_all(&root);
    }
}
