use crate::gguf::{inspect_gguf_file, inspect_hf_config_json, is_valid_safetensors_file};
use crate::trait_def::ModelProvider;
use crate::types::{
    file_mtime_epoch, DeleteOutcome, ModelArchMetadata, ModelFileEntry, ModelState,
    NormalizedModel, ProviderKind, ProviderStatus,
};
use exis_core::path_guard::PathGuard;
use exis_core::ref_count::{BlobRefGraph, DeleteMode, DeletePlan, ModelBlobRef};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Scans llama.cpp, Jan, GPT4All, KoboldCpp, and user-configured local model folders.
/// NEVER trusts file extensions blindly — validates GGUF magic bytes or safetensors + config.json.
#[derive(Clone, Debug)]
pub struct LocalGgufProvider {
    roots: Vec<(String, PathBuf)>,
}

type LocalGgufScanInfo = HashMap<String, (String, PathBuf, Option<ModelArchMetadata>)>;

/// Filters caller-supplied extra model directories so only canonical subdirectories strictly
/// inside the user's home directory are accepted (blocks `/`, `/etc`, `/System`, `$HOME` itself,
/// relative paths, traversal `..`, control chars, and symlinks escaping `$HOME`).
fn filter_extra_user_dirs_under_home(home: &Path, extra_user_dirs: Vec<PathBuf>) -> Vec<PathBuf> {
    let Ok(canon_home) = fs::canonicalize(home) else {
        return Vec::new();
    };
    if canon_home == Path::new("/") {
        return Vec::new();
    }
    let mut accepted = Vec::new();
    for dir in extra_user_dirs {
        let raw = dir.to_string_lossy();
        if raw.trim().is_empty() || raw.chars().any(|c| c.is_control()) || !dir.is_absolute() {
            continue;
        }
        if dir
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            continue;
        }
        let Ok(canon) = fs::canonicalize(&dir) else {
            continue;
        };
        if canon.is_dir()
            && canon != canon_home
            && canon.starts_with(&canon_home)
            && !accepted.contains(&canon)
        {
            accepted.push(canon);
        }
    }
    accepted
}

impl LocalGgufProvider {
    pub fn default_local(extra_user_dirs: Vec<PathBuf>) -> Self {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let mut roots = vec![
            ("Jan".into(), home.join("jan").join("models")),
            (
                "GPT4All".into(),
                home.join("Library")
                    .join("Application Support")
                    .join("nomic.ai")
                    .join("GPT4All"),
            ),
            ("llama.cpp / Local".into(), home.join("Models")),
            ("KoboldCpp".into(), home.join(".koboldcpp").join("models")),
        ];
        for d in filter_extra_user_dirs_under_home(&home, extra_user_dirs) {
            roots.push(("User Folder".into(), d));
        }
        Self { roots }
    }

    pub fn with_roots(roots: Vec<(String, PathBuf)>) -> Self {
        Self { roots }
    }

    fn scan_all(&self) -> (BlobRefGraph, LocalGgufScanInfo) {
        let mut graph = BlobRefGraph::new();
        let mut map = HashMap::new();

        for (label, root) in &self.roots {
            if !root.is_dir() {
                continue;
            }
            for entry in WalkDir::new(root)
                .max_depth(5)
                .follow_links(false)
                .into_iter()
                .flatten()
            {
                if !entry.file_type().is_file() {
                    continue;
                }
                let p = entry.path();
                if let Some(meta) = inspect_gguf_file(p) {
                    let id = p.to_string_lossy().to_string();
                    let sz = fs::metadata(p).map(|m| m.len()).unwrap_or(0);
                    graph.register_model(
                        id.clone(),
                        vec![ModelBlobRef {
                            path: p.to_path_buf(),
                            size_bytes: sz,
                            is_shared_blob: false,
                            is_symlink: false,
                            symlink_target: None,
                        }],
                    );
                    map.insert(id, (label.clone(), p.to_path_buf(), Some(meta)));
                    continue;
                }

                if p.file_name().and_then(|n| n.to_str()) == Some("config.json") {
                    let Some(dir) = p.parent() else {
                        continue;
                    };
                    let Some(meta) = inspect_hf_config_json(p) else {
                        continue;
                    };
                    let mut valid_st = false;
                    let mut refs = Vec::new();
                    for f in WalkDir::new(dir)
                        .max_depth(1)
                        .follow_links(false)
                        .into_iter()
                        .flatten()
                    {
                        if !f.file_type().is_file() {
                            continue;
                        }
                        if is_valid_safetensors_file(f.path()) {
                            valid_st = true;
                        }
                        let sz = fs::metadata(f.path()).map(|m| m.len()).unwrap_or(0);
                        refs.push(ModelBlobRef {
                            path: f.path().to_path_buf(),
                            size_bytes: sz,
                            is_shared_blob: false,
                            is_symlink: false,
                            symlink_target: None,
                        });
                    }
                    if valid_st {
                        let id = dir.to_string_lossy().to_string();
                        graph.register_model(id.clone(), refs);
                        map.insert(id, (label.clone(), dir.to_path_buf(), Some(meta)));
                    }
                }
            }
        }

        (graph, map)
    }
}

impl ModelProvider for LocalGgufProvider {
    fn kind(&self) -> ProviderKind {
        ProviderKind::LocalGguf
    }

    fn detect(&self) -> ProviderStatus {
        let existing = self.allowlisted_roots();
        ProviderStatus {
            provider: ProviderKind::LocalGguf,
            label: "GGUF / Local (llama.cpp, Jan, GPT4All, KoboldCpp)".into(),
            detected: !existing.is_empty(),
            api_reachable: false,
            root_paths: existing
                .iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect(),
            detail: if existing.is_empty() {
                "Yerel GGUF klasörü algılanmadı".into()
            } else {
                format!("{} yerel klasör taranıyor", existing.len())
            },
        }
    }

    fn allowlisted_roots(&self) -> Vec<PathBuf> {
        self.roots
            .iter()
            .filter(|(_, p)| p.is_dir())
            .map(|(_, p)| p.clone())
            .collect()
    }

    fn list_installed(&self) -> Vec<NormalizedModel> {
        let (graph, map) = self.scan_all();
        let mut out = Vec::new();
        for (id, (label, primary, meta)) in map {
            let (total, shared, net) = graph.size_breakdown(&id);
            let display_name = primary
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&id)
                .to_string();
            let plan = graph.plan_delete(&label, &id, DeleteMode::Safe, false);
            let files = plan
                .files_to_remove
                .into_iter()
                .map(|f| ModelFileEntry {
                    path: f.path,
                    size_bytes: f.size_bytes,
                    is_symlink: f.is_symlink,
                    symlink_target: f.symlink_target,
                    is_shared_blob: false,
                    shared_with: Vec::new(),
                })
                .collect();
            out.push(NormalizedModel {
                id,
                name: display_name,
                provider: ProviderKind::LocalGguf,
                provider_label: label,
                state: ModelState::OnDisk,
                total_size_bytes: total,
                shared_size_bytes: shared,
                net_reclaimable_bytes: net,
                vram_bytes: None,
                quantization: meta.as_ref().and_then(|m| m.quantization.clone()),
                last_used_epoch: file_mtime_epoch(&primary),
                primary_path: Some(primary.to_string_lossy().to_string()),
                symlink_target: None,
                files,
                metadata: meta,
                can_unload: false,
                can_delete: true,
                read_only_endpoint: None,
            });
        }
        out.sort_by_key(|m| std::cmp::Reverse(m.total_size_bytes));
        out
    }

    fn list_loaded(&self) -> Vec<NormalizedModel> {
        Vec::new()
    }

    fn inspect_metadata(&self, model_id: &str) -> Option<ModelArchMetadata> {
        let (_, map) = self.scan_all();
        map.get(model_id).and_then(|(_, _, m)| m.clone())
    }

    fn unload(&self, _model_id: &str) -> Result<bool, String> {
        Err("Yerel disk dosyaları bellekten boşaltılamaz.".into())
    }

    fn plan_delete(&self, model_id: &str, mode: DeleteMode) -> Result<DeletePlan, String> {
        let (graph, map) = self.scan_all();
        let Some((label, _, _)) = map.get(model_id) else {
            return Err(format!("Yerel model bulunamadı: {model_id}"));
        };
        Ok(graph.plan_delete(label, model_id, mode, false))
    }

    fn apply_delete(
        &self,
        model_id: &str,
        mode: DeleteMode,
        confirmed: bool,
        second_confirm: bool,
    ) -> Result<DeleteOutcome, String> {
        if !confirmed {
            return Err("Silme için açık kullanıcı onayı gereklidir.".into());
        }
        if mode == DeleteMode::CleanComplete && !second_confirm {
            return Err("Artıksız tam silme için ikinci onay zorunludur.".into());
        }
        let plan = self.plan_delete(model_id, mode)?;
        let guard = PathGuard::new(self.allowlisted_roots());
        let mut removed_paths = Vec::new();
        let mut trashed_paths = Vec::new();
        let mut freed = 0u64;

        for item in &plan.files_to_remove {
            let validated = guard
                .validate_target(Path::new(&item.path))
                .map_err(|e| format!("PathGuard reddetti ({}): {e}", item.path))?;
            if mode == DeleteMode::Safe {
                let _ = exis_macos::move_to_trash(&validated.path)?;
                trashed_paths.push(item.path.clone());
            } else {
                fs::remove_file(&validated.path)
                    .map_err(|e| format!("Dosya silinemedi ({}): {e}", item.path))?;
                removed_paths.push(item.path.clone());
            }
            freed = freed.saturating_add(item.size_bytes);
        }

        Ok(DeleteOutcome {
            model_id: model_id.to_string(),
            provider: ProviderKind::LocalGguf,
            removed_paths,
            trashed_paths,
            preserved_shared_paths: Vec::new(),
            freed_bytes: freed,
            used_provider_api: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extra_user_dirs_rejects_paths_outside_home_and_symlink_escapes() {
        let base = std::env::temp_dir().join(format!("exis-gguf-home-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let fake_home = base.join("home");
        let allowed_sub = fake_home.join("MyModels");
        let outside_dir = base.join("outside");
        fs::create_dir_all(&allowed_sub).expect("mkdir allowed");
        fs::create_dir_all(&outside_dir).expect("mkdir outside");

        let mut candidates = vec![
            PathBuf::from("/"),
            PathBuf::from("/etc"),
            fake_home.clone(),
            outside_dir.clone(),
            allowed_sub.join("..").join("MyModels"),
            allowed_sub.clone(),
        ];

        #[cfg(unix)]
        {
            let escape_link = fake_home.join("escape_link");
            std::os::unix::fs::symlink(&outside_dir, &escape_link).expect("symlink");
            candidates.push(escape_link);
        }

        let accepted = filter_extra_user_dirs_under_home(&fake_home, candidates);
        let expected = fs::canonicalize(&allowed_sub).expect("canon allowed");
        assert_eq!(accepted, vec![expected]);

        let _ = fs::remove_dir_all(&base);
    }
}
