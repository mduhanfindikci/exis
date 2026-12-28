#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

use exis_core::kv_estimator::KvCachePrecision;
use exis_core::optimizer::{recommend_optimizations, MeasuredRuntimeSnapshot, OptimizationAdvice};
use exis_core::Metric;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BenchBackend {
    Ollama,
    OpenAiLocal,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BenchmarkRequest {
    pub backend: BenchBackend,
    pub base_url: String,
    pub model: String,
    pub prompt: String,
    pub num_predict: u32,
    pub context_length: Option<u32>,
    pub disable_thinking: bool,
    pub kv_cache_type: Option<String>,
    pub flash_attention: Option<bool>,
}

impl BenchmarkRequest {
    pub fn default_ollama(model: impl Into<String>) -> Self {
        Self {
            backend: BenchBackend::Ollama,
            base_url: "http://127.0.0.1:11434".into(),
            model: model.into(),
            prompt: "Summarize why unified memory bandwidth matters for local LLM inference on Apple Silicon in three concise sentences.".into(),
            num_predict: 128,
            context_length: Some(4096),
            disable_thinking: false,
            kv_cache_type: None,
            flash_attention: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BenchmarkResult {
    pub model: String,
    pub backend: BenchBackend,
    pub gen_tokens_per_sec: Metric<f64>,
    pub prompt_eval_tokens_per_sec: Metric<f64>,
    pub load_duration_ms: Metric<u64>,
    pub ttft_ms: Metric<u64>,
    pub prompt_tokens: u64,
    pub eval_tokens: u64,
    pub wall_time_ms: u64,
    pub gpu_offload_pct: Metric<f64>,
    pub swap_before_bytes: u64,
    pub swap_after_bytes: u64,
    pub swap_delta_bytes: u64,
    pub mem_pressure_after: String,
    pub cpu_temp_before_c: Metric<f64>,
    pub cpu_temp_after_c: Metric<f64>,
    pub thermal_delta_c: Metric<f64>,
    #[serde(default)]
    pub response_preview: String,
    pub advice: Vec<OptimizationAdvice>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BenchmarkComparison {
    pub model: String,
    pub gen_tok_s_before: Option<f64>,
    pub gen_tok_s_after: Option<f64>,
    pub gen_speedup_pct: Option<f64>,
    pub ttft_delta_ms: Option<i64>,
    pub swap_delta_change_bytes: i64,
    pub summary_tr: String,
    pub summary_en: String,
}

const MAX_BENCH_HTTP_BODY_BYTES: u64 = 4 * 1024 * 1024;

/// Validates that benchmark target URLs are strictly loopback (`127.0.0.1`, `localhost`, `[::1]`).
/// Delegates to the single hardened implementation in `exis-core`.
pub fn is_loopback_bench_url(url: &str) -> bool {
    exis_core::is_strictly_loopback_url(url)
}

fn bench_agent(timeout_secs: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout_secs)))
        .max_redirects(0)
        .proxy(None)
        .build()
        .new_agent()
}

fn read_bounded_bench_body(resp: ureq::http::Response<ureq::Body>) -> Result<String, ureq::Error> {
    let mut body = resp.into_body();
    body.with_config()
        .limit(MAX_BENCH_HTTP_BODY_BYTES)
        .read_to_string()
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParsedOllamaGenerateMetrics {
    pub gen_tps: Metric<f64>,
    pub prompt_tps: Metric<f64>,
    pub load_ms: Metric<u64>,
    pub ttft_ms: Metric<u64>,
    pub prompt_tokens: u64,
    pub eval_tokens: u64,
    pub response_preview: String,
}

/// Pure parser for Ollama `/api/generate` (`stream: false`) response telemetry.
pub fn parse_ollama_generate_metrics(
    raw_json: &str,
) -> Result<ParsedOllamaGenerateMetrics, String> {
    let v: serde_json::Value =
        serde_json::from_str(raw_json).map_err(|e| format!("Geçersiz Ollama JSON yanıtı: {e}"))?;
    let eval_count = v.get("eval_count").and_then(|x| x.as_u64()).unwrap_or(0);
    let eval_ns = v.get("eval_duration").and_then(|x| x.as_u64()).unwrap_or(0);
    let prompt_count = v
        .get("prompt_eval_count")
        .and_then(|x| x.as_u64())
        .unwrap_or(0);
    let prompt_ns = v
        .get("prompt_eval_duration")
        .and_then(|x| x.as_u64())
        .unwrap_or(0);
    let load_ns = v.get("load_duration").and_then(|x| x.as_u64());

    let gen_tps = if eval_count > 0 && eval_ns > 0 {
        let tps = (eval_count as f64) / (eval_ns as f64 / 1_000_000_000.0);
        Metric::Value((tps * 100.0).round() / 100.0)
    } else {
        Metric::Unavailable("eval_duration veya eval_count sıfır".into())
    };

    let prompt_tps = if prompt_count > 0 && prompt_ns > 0 {
        let tps = (prompt_count as f64) / (prompt_ns as f64 / 1_000_000_000.0);
        Metric::Value((tps * 100.0).round() / 100.0)
    } else {
        Metric::Unavailable("prompt_eval_duration okunamadı".into())
    };

    let load_ms = match load_ns {
        Some(ns) => Metric::Value(ns / 1_000_000),
        None => Metric::Unavailable("load_duration alanı yok".into()),
    };

    // TTFT ≈ load_duration + prompt_eval_duration for non-streaming Ollama responses
    let ttft_ms = match (load_ns, prompt_ns) {
        (Some(l), p) if l > 0 || p > 0 => Metric::Value(l.saturating_add(p) / 1_000_000),
        _ => Metric::Unavailable("TTFT zamanlaması okunamadı".into()),
    };

    let response_preview = v
        .get("response")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .chars()
        .take(600)
        .collect();

    Ok(ParsedOllamaGenerateMetrics {
        gen_tps,
        prompt_tps,
        load_ms,
        ttft_ms,
        prompt_tokens: prompt_count,
        eval_tokens: eval_count,
        response_preview,
    })
}

/// Pure parser for Ollama `/api/ps` GPU offload percentage (`size_vram / size * 100`).
pub fn parse_ollama_ps_gpu_offload_pct(raw_json: &str, model_name: &str) -> Metric<f64> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(raw_json) else {
        return Metric::Unavailable("Ollama /api/ps ayrıştırılamadı".into());
    };
    let Some(arr) = v.get("models").and_then(|m| m.as_array()) else {
        return Metric::Unavailable("Ollama /api/ps model listesi yok".into());
    };
    for item in arr {
        let name = item.get("name").and_then(|n| n.as_str()).unwrap_or("");
        if name.eq_ignore_ascii_case(model_name) || name.starts_with(model_name) {
            let total = item.get("size").and_then(|x| x.as_u64()).unwrap_or(0);
            let vram = item.get("size_vram").and_then(|x| x.as_u64()).unwrap_or(0);
            if total > 0 {
                let pct = ((vram as f64 / total as f64) * 100.0).clamp(0.0, 100.0);
                return Metric::Value((pct * 10.0).round() / 10.0);
            }
        }
    }
    Metric::Unavailable("Model /api/ps çıktısında aktif bulunamadı".into())
}

/// Pure parser for local OpenAI-compatible `/v1/chat/completions` responses.
pub fn parse_openai_chat_metrics(
    raw_json: &str,
    wall_time_ms: u64,
) -> Result<(Metric<f64>, u64, u64), String> {
    let v: serde_json::Value =
        serde_json::from_str(raw_json).map_err(|e| format!("Geçersiz OpenAI JSON yanıtı: {e}"))?;
    let prompt_tokens = v
        .pointer("/usage/prompt_tokens")
        .and_then(|x| x.as_u64())
        .unwrap_or(0);
    let completion_tokens = v
        .pointer("/usage/completion_tokens")
        .and_then(|x| x.as_u64())
        .unwrap_or(0);
    let gen_tps = if completion_tokens > 0 && wall_time_ms > 0 {
        let tps = (completion_tokens as f64) / (wall_time_ms as f64 / 1000.0);
        Metric::Value((tps * 100.0).round() / 100.0)
    } else {
        Metric::Unavailable("usage.completion_tokens veya süre yetersiz".into())
    };
    Ok((gen_tps, prompt_tokens, completion_tokens))
}

/// Runs a live loopback benchmark and correlates it with single-source RAM/swap & thermal sensors.
pub fn run_benchmark(req: &BenchmarkRequest) -> Result<BenchmarkResult, String> {
    if !is_loopback_bench_url(&req.base_url) {
        return Err(
            "Güvenlik politikası: Hız testi yalnızca yerel 127.0.0.1 / localhost uç noktalarında çalıştırılabilir."
                .into(),
        );
    }
    if req.model.trim().is_empty() {
        return Err("Hız testi için model adı boş olamaz.".into());
    }

    let mem_before = exis_macos::read_system_memory();
    let swap_before = mem_before.value().map(|m| m.swap_used_bytes).unwrap_or(0);
    let hw_before = exis_macos::read_cached_hw_or_live(Duration::from_secs(1));
    let cpu_before = hw_before
        .sensors
        .iter()
        .find(|s| s.name == "CPU Core Average")
        .map(|s| s.temp_c.clone())
        .unwrap_or_else(|| Metric::Unavailable("CPU sıcaklık sensörü yok".into()));

    let base = req.base_url.trim_end_matches('/');
    let agent = bench_agent(120);
    let started = Instant::now();

    let (
        gen_tps,
        prompt_tps,
        load_ms,
        ttft_ms,
        prompt_tokens,
        eval_tokens,
        gpu_offload,
        response_preview,
    ) = match req.backend {
        BenchBackend::Ollama => {
            let mut options = serde_json::json!({
                "num_predict": req.num_predict.clamp(16, 4096),
            });
            if let Some(ctx) = req.context_length {
                options["num_ctx"] = serde_json::json!(ctx.clamp(512, 131_072));
            }
            let mut payload = serde_json::json!({
                "model": req.model,
                "prompt": req.prompt,
                "stream": false,
                "options": options,
            });
            if req.disable_thinking {
                payload["think"] = serde_json::json!(false);
            }
            let resp = agent
                .post(&format!("{base}/api/generate"))
                .header("Content-Type", "application/json")
                .send(payload.to_string())
                .map_err(|e| format!("Ollama /api/generate başarısız: {e}"))?;
            let body = read_bounded_bench_body(resp)
                .map_err(|e| format!("Ollama yanıtı okunamadı: {e}"))?;
            let parsed = parse_ollama_generate_metrics(&body)?;

            // Query /api/ps right after generation while the model is still warm in memory
            let gpu_pct = match agent.get(&format!("{base}/api/ps")).call() {
                Ok(ps_resp) => match read_bounded_bench_body(ps_resp) {
                    Ok(ps_body) => parse_ollama_ps_gpu_offload_pct(&ps_body, &req.model),
                    Err(_) => Metric::Unavailable("/api/ps gövdesi okunamadı".into()),
                },
                Err(_) => Metric::Unavailable("/api/ps erişilemedi".into()),
            };
            (
                parsed.gen_tps,
                parsed.prompt_tps,
                parsed.load_ms,
                parsed.ttft_ms,
                parsed.prompt_tokens,
                parsed.eval_tokens,
                gpu_pct,
                parsed.response_preview,
            )
        }
        BenchBackend::OpenAiLocal => {
            let payload = serde_json::json!({
                "model": req.model,
                "messages": [{"role": "user", "content": req.prompt}],
                "max_tokens": req.num_predict.clamp(16, 4096),
                "stream": false
            });
            let resp = agent
                .post(&format!("{base}/v1/chat/completions"))
                .header("Content-Type", "application/json")
                .send(payload.to_string())
                .map_err(|e| format!("Yerel OpenAI /v1/chat/completions başarısız: {e}"))?;
            let body = read_bounded_bench_body(resp)
                .map_err(|e| format!("OpenAI yanıtı okunamadı: {e}"))?;
            let elapsed_ms = started.elapsed().as_millis() as u64;
            let (gt, pc, ec) = parse_openai_chat_metrics(&body, elapsed_ms)?;
            let preview: String = serde_json::from_str::<serde_json::Value>(&body)
                .ok()
                .and_then(|v| {
                    v.pointer("/choices/0/message/content")
                        .and_then(|s| s.as_str())
                        .map(str::to_string)
                })
                .unwrap_or_default()
                .trim()
                .chars()
                .take(600)
                .collect();
            (
                gt,
                Metric::Unsupported,
                Metric::Unsupported,
                Metric::Unsupported,
                pc,
                ec,
                Metric::Unsupported,
                preview,
            )
        }
    };

    let wall_time_ms = started.elapsed().as_millis() as u64;
    let mem_after = exis_macos::read_system_memory();
    let swap_after = mem_after.value().map(|m| m.swap_used_bytes).unwrap_or(0);
    let swap_delta = swap_after.saturating_sub(swap_before);
    let pressure_after = match exis_macos::read_memory_pressure_level().copied_value() {
        Some(1) => "Normal".into(),
        Some(2) => "Uyarı".into(),
        Some(4) => "Kritik".into(),
        _ => "Bilinmiyor".into(),
    };

    let hw_after = exis_macos::refresh_and_cache_hw();
    let cpu_after = hw_after
        .sensors
        .iter()
        .find(|s| s.name == "CPU Core Average")
        .map(|s| s.temp_c.clone())
        .unwrap_or_else(|| Metric::Unavailable("CPU sıcaklık sensörü yok".into()));

    let thermal_delta = match (cpu_before.copied_value(), cpu_after.copied_value()) {
        (Some(b), Some(a)) => Metric::Value(((a - b) * 10.0).round() / 10.0),
        _ => Metric::Unavailable("Öncesi/sonrası sıcaklık farkı hesaplanamadı".into()),
    };

    let advice = recommend_optimizations(&MeasuredRuntimeSnapshot {
        flash_attention: req.flash_attention.unwrap_or(false),
        kv_cache_type: req
            .kv_cache_type
            .as_deref()
            .map(KvCachePrecision::parse)
            .unwrap_or(KvCachePrecision::F16),
        context_length: req.context_length.unwrap_or(4096),
        num_parallel: 1,
        max_loaded_models: 1,
        swap_delta_bytes: swap_delta,
        gpu_offload_pct: gpu_offload.copied_value(),
        gen_tokens_per_sec: gen_tps.copied_value(),
        cpu_temp_c: cpu_after.copied_value(),
        is_fanless: hw_after.fans.is_empty(),
        is_gguf_format: req.backend == BenchBackend::Ollama,
    });

    Ok(BenchmarkResult {
        model: req.model.clone(),
        backend: req.backend.clone(),
        gen_tokens_per_sec: gen_tps,
        prompt_eval_tokens_per_sec: prompt_tps,
        load_duration_ms: load_ms,
        ttft_ms,
        prompt_tokens,
        eval_tokens,
        wall_time_ms,
        gpu_offload_pct: gpu_offload,
        swap_before_bytes: swap_before,
        swap_after_bytes: swap_after,
        swap_delta_bytes: swap_delta,
        mem_pressure_after: pressure_after,
        cpu_temp_before_c: cpu_before,
        cpu_temp_after_c: cpu_after,
        thermal_delta_c: thermal_delta,
        response_preview,
        advice,
    })
}

/// Compares a "before optimization" benchmark against an "after optimization" run.
pub fn compare_benchmarks(
    before: &BenchmarkResult,
    after: &BenchmarkResult,
) -> BenchmarkComparison {
    let b_tps = before.gen_tokens_per_sec.copied_value();
    let a_tps = after.gen_tokens_per_sec.copied_value();
    let speedup_pct = match (b_tps, a_tps) {
        (Some(b), Some(a)) if b > 0.0 => Some((((a - b) / b) * 1000.0).round() / 10.0),
        _ => None,
    };
    let ttft_delta_ms = match (before.ttft_ms.copied_value(), after.ttft_ms.copied_value()) {
        (Some(b), Some(a)) => Some(a as i64 - b as i64),
        _ => None,
    };
    let swap_change = after.swap_delta_bytes as i64 - before.swap_delta_bytes as i64;

    let (summary_tr, summary_en) = match speedup_pct {
        Some(pct) if pct > 0.0 => (
            format!("Üretim hızı %{pct:.1} arttı."),
            format!("Generation throughput improved by {pct:.1}%."),
        ),
        Some(pct) if pct < 0.0 => (
            format!(
                "Üretim hızı %{:.1} düştü; önceki ayara geri dönülebilir.",
                pct.abs()
            ),
            format!(
                "Generation throughput decreased by {:.1}%; you can undo to the previous setting.",
                pct.abs()
            ),
        ),
        _ => (
            "Hız farkı ölçüldü.".into(),
            "Throughput delta measured.".into(),
        ),
    };

    BenchmarkComparison {
        model: after.model.clone(),
        gen_tok_s_before: b_tps,
        gen_tok_s_after: a_tps,
        gen_speedup_pct: speedup_pct,
        ttft_delta_ms,
        swap_delta_change_bytes: swap_change,
        summary_tr,
        summary_en,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ollama_generate_and_ps_parsers_extract_exact_tps_ttft_and_gpu_ratio() {
        let gen_json = r#"{
            "model": "llama3.1:8b",
            "load_duration": 420000000,
            "prompt_eval_count": 64,
            "prompt_eval_duration": 160000000,
            "eval_count": 120,
            "eval_duration": 2000000000
        }"#;
        let parsed = parse_ollama_generate_metrics(gen_json).expect("parse");
        assert_eq!(parsed.gen_tps.copied_value(), Some(60.0));
        assert_eq!(parsed.prompt_tps.copied_value(), Some(400.0));
        assert_eq!(parsed.load_ms.copied_value(), Some(420));
        assert_eq!(parsed.ttft_ms.copied_value(), Some(580));
        assert_eq!(parsed.prompt_tokens, 64);
        assert_eq!(parsed.eval_tokens, 120);

        let ps_json = r#"{
            "models": [
                {"name": "llama3.1:8b", "size": 5000000000, "size_vram": 4500000000}
            ]
        }"#;
        let gpu = parse_ollama_ps_gpu_offload_pct(ps_json, "llama3.1:8b");
        assert_eq!(gpu.copied_value(), Some(90.0));
    }

    #[test]
    fn bench_rejects_remote_urls_fail_closed() {
        let mut req = BenchmarkRequest::default_ollama("llama3.1:8b");
        req.base_url = "https://api.example.com".into();
        assert!(run_benchmark(&req).is_err());
        assert!(is_loopback_bench_url("http://127.0.0.1:11434"));
        assert!(is_loopback_bench_url("http://localhost:1234"));
        assert!(is_loopback_bench_url("http://[::1]:8080"));
        assert!(!is_loopback_bench_url("http://192.168.1.5:11434"));
        assert!(!is_loopback_bench_url("http://127.0.0.1:80@evil.com"));
        assert!(!is_loopback_bench_url("http://localhost@evil.com"));
        assert!(!is_loopback_bench_url("http://[::1]:80@evil.com"));
    }

    #[test]
    fn compare_benchmarks_calculates_speedup_and_swap_reduction() {
        let make = |tps: f64, ttft: u64, swap: u64| BenchmarkResult {
            model: "qwen2.5:14b".into(),
            backend: BenchBackend::Ollama,
            gen_tokens_per_sec: Metric::Value(tps),
            prompt_eval_tokens_per_sec: Metric::Value(200.0),
            load_duration_ms: Metric::Value(300),
            ttft_ms: Metric::Value(ttft),
            prompt_tokens: 50,
            eval_tokens: 100,
            wall_time_ms: 4000,
            gpu_offload_pct: Metric::Value(100.0),
            swap_before_bytes: 0,
            swap_after_bytes: swap,
            swap_delta_bytes: swap,
            mem_pressure_after: "Normal".into(),
            cpu_temp_before_c: Metric::Value(50.0),
            cpu_temp_after_c: Metric::Value(62.0),
            thermal_delta_c: Metric::Value(12.0),
            response_preview: "Sample reply.".into(),
            advice: Vec::new(),
        };
        let cmp = compare_benchmarks(&make(20.0, 900, 500_000_000), &make(30.0, 600, 0));
        assert_eq!(cmp.gen_speedup_pct, Some(50.0));
        assert_eq!(cmp.ttft_delta_ms, Some(-300));
        assert_eq!(cmp.swap_delta_change_bytes, -500_000_000);
    }
}
