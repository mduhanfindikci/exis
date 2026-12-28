#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

pub mod kv_estimator;
pub mod memory;
pub mod metric;
pub mod net;
pub mod optimizer;
pub mod path_guard;
pub mod ref_count;
pub mod storage;
pub mod telemetry;
pub mod thermal;
pub mod transaction;

pub use kv_estimator::{
    compute_kv_cache_bytes, compute_runtime_overhead_bytes, estimate_cloud_savings,
    evaluate_model_fit, CloudSavingsEstimate, CloudSavingsInput, FitRecommendation, FitStatus,
    HardwareBudgetInput, KvCachePrecision, ModelFitDiagnosis, ModelMemoryInput,
};
pub use memory::{compute_memory, compute_reclaimed_bytes, MemoryBreakdown, RawVmCounters};
pub use metric::Metric;
pub use net::is_strictly_loopback_url;
pub use optimizer::{
    builtin_optimization_profiles, recommend_optimizations, AdviceSeverity,
    MeasuredRuntimeSnapshot, OptimizationAdvice, OptimizationProfile, ProfileId,
};
pub use path_guard::{inspect_path, PathGuard, PathGuardError, PathInspection, ValidatedTarget};
pub use ref_count::{
    BlobRefGraph, DeleteMode, DeletePlan, ModelBlobRef, PlannedRemovalItem, PreservedSharedItem,
};
pub use storage::{
    compute_kv_comparison_matrix, AppLeftoverPlan, CacheCategoryId, CacheCategoryReport,
    InstalledAppEntry, KvScenarioRow, LargeFileEntry, LeftoverItem, StorageCleanupResult,
    StorageOverview,
};
pub use telemetry::{
    build_sparkline_points, BatteryHealth, LaunchAgentItem, TelemetryHistory, TelemetryRingBuffer,
};
pub use thermal::{
    classify_legacy_helper_meta, is_fan_helper_arg_allowed, FanReading, LegacyHelperAudit,
    TempSensorReading, ThermalCapabilities,
};
pub use transaction::{
    sha256_hex, ConfigDiff, DiffEntry, JournalEntry, TransactionEngine, TransactionStatus,
};
