use serde::{Deserialize, Serialize};

// ==================== DATA MODELS ====================

#[derive(Deserialize, Default)]
pub(crate) struct OllamaPsResponse {
    #[serde(default)]
    pub(crate) models: Vec<OllamaModel>,
}

#[derive(Deserialize, Serialize, Default, Debug, Clone)]
pub(crate) struct OllamaModel {
    #[serde(default)]
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) size: u64,
    #[serde(default)]
    pub(crate) size_vram: u64,
}

#[derive(Deserialize, Default)]
pub(crate) struct OllamaTagsResponse {
    #[serde(default)]
    pub(crate) models: Vec<InstalledModel>,
}

#[derive(Deserialize, Serialize, Default, Debug, Clone)]
pub(crate) struct InstalledModel {
    #[serde(default)]
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) size: u64,
}

#[derive(Deserialize, Default)]
pub(crate) struct OpenAiModelsResponse {
    #[serde(default)]
    pub(crate) data: Vec<OpenAiModel>,
}

#[derive(Deserialize, Default)]
pub(crate) struct OpenAiModel {
    #[serde(default)]
    pub(crate) id: String,
}

#[derive(Serialize, Clone)]
pub(crate) struct TempSensor {
    pub(crate) name: String,
    pub(crate) category: String,
    pub(crate) icon: String, // "wifi" | "cpu" | "gpu" | "mem" | "power" | "ssd"
    pub(crate) temp_c: f64,
}

#[derive(Serialize, Clone)]
pub(crate) struct FanInfo {
    pub(crate) name: String,
    pub(crate) current_rpm: u32,
    pub(crate) min_rpm: u32,
    pub(crate) max_rpm: u32,
}

#[derive(Serialize, Clone)]
pub(crate) struct ActiveEngine {
    pub(crate) name: String,
    pub(crate) detail: String,
    pub(crate) active_workload: bool,
}

#[derive(Serialize, Clone)]
pub(crate) struct PortStatus {
    pub(crate) name: String,
    pub(crate) port: u16,
    pub(crate) open: bool,
    pub(crate) latency_ms: Option<u64>,
}

#[derive(Serialize, Clone)]
pub(crate) struct ProcessEntry {
    pub(crate) name: String,
    pub(crate) mem_bytes: u64,
    pub(crate) can_close: bool,
}

#[derive(Serialize, Clone)]
pub(crate) struct CleanResult {
    pub(crate) closed_apps: Vec<String>,
    pub(crate) unloaded_models: usize,
    pub(crate) reclaimed_bytes: u64,
}

#[derive(Serialize, Clone)]
pub(crate) struct SystemSnapshot {
    pub(crate) chip_name: String,
    pub(crate) gpu_model: String,
    pub(crate) gpu_utilization_pct: Option<f32>,
    pub(crate) gpu_unified_mem_bytes: Option<u64>,
    pub(crate) gpu_updated_at_epoch: Option<u64>,
    pub(crate) model_id: String,
    pub(crate) os_version: String,
    pub(crate) total_mem: u64,
    pub(crate) used_mem: u64,
    pub(crate) avail_mem: u64,
    pub(crate) used_swap: u64,
    pub(crate) total_swap: u64,
    pub(crate) ram_pct: f64,
    pub(crate) cpu_pct: f32,
    pub(crate) ssd_avail: u64,
    pub(crate) ssd_total: u64,
    pub(crate) mem_pressure: String,
    pub(crate) gpu_limit_gb: f64,
    pub(crate) cpu_temp_c: Option<f64>,
    pub(crate) gpu_temp_c: Option<f64>,
    pub(crate) ssd_temp_c: Option<f64>,
    pub(crate) sensors: Vec<TempSensor>,
    pub(crate) fans: Vec<FanInfo>,
    pub(crate) fan_helper_ready: bool,
    pub(crate) fan_helper_installed: bool,
    pub(crate) fan_helper_outdated: bool,
    pub(crate) fan_safety_override: bool,
    pub(crate) fan_thermal_state: String,
    pub(crate) fan_ai_boost_active: bool,
    pub(crate) engines: Vec<ActiveEngine>,
    pub(crate) ollama_loaded: Vec<OllamaModel>,
    pub(crate) installed_models: Vec<InstalledModel>,
    pub(crate) top_procs: Vec<ProcessEntry>,
    pub(crate) cleanable_apps: Vec<ProcessEntry>,
    pub(crate) ports: Vec<PortStatus>,
    pub(crate) launch_at_login: bool,
}

#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct OllamaTuning {
    pub(crate) flash_attention: bool,
    pub(crate) kv_cache_type: String,
    pub(crate) keep_alive: String,
    pub(crate) max_loaded_models: String,
    pub(crate) num_parallel: String,
    #[serde(default)]
    pub(crate) has_plist_backup: bool,
}
