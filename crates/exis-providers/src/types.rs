use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    Ollama,
    LmStudio,
    MlxHuggingFace,
    LocalGguf,
    OpenAiCompatible,
}

impl ProviderKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Ollama => "Ollama",
            Self::LmStudio => "LM Studio",
            Self::MlxHuggingFace => "MLX / Hugging Face",
            Self::LocalGguf => "GGUF / Local",
            Self::OpenAiCompatible => "Local OpenAI API",
        }
    }

    pub fn from_str_id(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "ollama" => Some(Self::Ollama),
            "lm_studio" | "lmstudio" | "lm studio" => Some(Self::LmStudio),
            "mlx_hugging_face" | "mlx" | "huggingface" | "hf" => Some(Self::MlxHuggingFace),
            "local_gguf" | "gguf" | "llama_cpp" | "jan" | "gpt4all" | "koboldcpp" => {
                Some(Self::LocalGguf)
            }
            "open_ai_compatible" | "openai_compatible" | "openai" => Some(Self::OpenAiCompatible),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelState {
    Loaded,
    OnDisk,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelFileEntry {
    pub path: String,
    pub size_bytes: u64,
    pub is_symlink: bool,
    pub symlink_target: Option<String>,
    pub is_shared_blob: bool,
    pub shared_with: Vec<String>,
}

/// Architecture fields extracted from Ollama `/api/show`, GGUF headers, or HF `config.json`.
/// Directly feeds EXIS KV-cache & VRAM fit estimator.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelArchMetadata {
    pub format: String,
    pub family: Option<String>,
    pub parameter_size: Option<String>,
    pub quantization: Option<String>,
    pub context_length: Option<u32>,
    pub num_layers: Option<u32>,
    pub num_kv_heads: Option<u32>,
    pub head_dim: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizedModel {
    pub id: String,
    pub name: String,
    pub provider: ProviderKind,
    pub provider_label: String,
    pub state: ModelState,
    pub total_size_bytes: u64,
    pub shared_size_bytes: u64,
    pub net_reclaimable_bytes: u64,
    pub vram_bytes: Option<u64>,
    pub quantization: Option<String>,
    pub last_used_epoch: Option<u64>,
    pub primary_path: Option<String>,
    pub symlink_target: Option<String>,
    pub files: Vec<ModelFileEntry>,
    pub metadata: Option<ModelArchMetadata>,
    pub can_unload: bool,
    pub can_delete: bool,
    pub read_only_endpoint: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderStatus {
    pub provider: ProviderKind,
    pub label: String,
    pub detected: bool,
    pub api_reachable: bool,
    pub root_paths: Vec<String>,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeleteOutcome {
    pub model_id: String,
    pub provider: ProviderKind,
    pub removed_paths: Vec<String>,
    pub trashed_paths: Vec<String>,
    pub preserved_shared_paths: Vec<String>,
    pub freed_bytes: u64,
    pub used_provider_api: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnifiedModelInventory {
    pub providers: Vec<ProviderStatus>,
    pub models: Vec<NormalizedModel>,
    pub total_disk_bytes: u64,
    pub unique_disk_bytes: u64,
    pub loaded_count: usize,
}

pub const MAX_LOCAL_HTTP_BODY_BYTES: u64 = 1024 * 1024;

pub fn local_http_agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .max_redirects(0)
        .proxy(None)
        .build()
        .new_agent()
}

pub fn read_bounded_body(
    resp: ureq::http::Response<ureq::Body>,
    max_bytes: u64,
) -> Result<String, ureq::Error> {
    let mut body = resp.into_body();
    body.with_config().limit(max_bytes).read_to_string()
}

/// Validates that a local endpoint host is strictly loopback (`127.0.0.1`, `localhost`, `[::1]`).
/// Delegates to the single hardened implementation in `exis-core`.
pub fn is_strictly_loopback_url(url: &str) -> bool {
    exis_core::is_strictly_loopback_url(url)
}

pub fn file_mtime_epoch(path: &std::path::Path) -> Option<u64> {
    std::fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_validator_rejects_remote_and_spoofed_hosts() {
        assert!(is_strictly_loopback_url("http://127.0.0.1:11434/api/tags"));
        assert!(is_strictly_loopback_url("http://localhost:8080/v1/models"));
        assert!(is_strictly_loopback_url("http://[::1]:8000/v1/models"));
        assert!(!is_strictly_loopback_url(
            "http://127.0.0.1.evil.com/v1/models"
        ));
        assert!(!is_strictly_loopback_url(
            "http://localhost.evil.com/v1/models"
        ));
        assert!(!is_strictly_loopback_url(
            "https://api.openai.com/v1/models"
        ));
        assert!(!is_strictly_loopback_url("http://192.168.1.50:11434"));
        assert!(!is_strictly_loopback_url(
            "http://127.0.0.1:80@evil.com/v1/models"
        ));
        assert!(!is_strictly_loopback_url(
            "http://localhost@evil.com/v1/models"
        ));
    }
}
