use super::*;
use std::net::{SocketAddr, TcpStream};

pub(crate) fn is_valid_ai_health_body(port: u16, body: &str) -> bool {
    let lower = body.to_ascii_lowercase();
    match port {
        8080 => {
            lower.contains("\"status\"")
                || lower.contains("\"data\"")
                || lower.contains("\"models\"")
                || lower.contains("\"slots\"")
        }
        8000 => {
            lower.contains("\"data\"")
                || lower.contains("\"object\"")
                || lower.contains("\"models\"")
        }
        8188 => {
            lower.contains("\"system\"")
                || lower.contains("\"devices\"")
                || lower.contains("comfyui")
        }
        _ => true,
    }
}

pub(crate) fn verify_ai_service_http(port: u16) -> bool {
    let paths: &[&str] = match port {
        8080 => &["/health", "/v1/models"],
        8000 => &["/v1/models"],
        8188 => &["/system_stats"],
        _ => return true,
    };
    let agent = local_http_agent(Duration::from_millis(180));
    for path in paths {
        let url = format!("http://127.0.0.1:{port}{path}");
        if let Ok(resp) = agent.get(&url).call() {
            if let Ok(body) = read_bounded_body(resp, MAX_LOCAL_HTTP_BODY_BYTES) {
                if is_valid_ai_health_body(port, &body) {
                    return true;
                }
            }
        }
    }
    false
}

pub(crate) fn probe_port(name: &str, port: u16) -> PortStatus {
    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
    let start = Instant::now();
    let tcp_open = TcpStream::connect_timeout(&addr, Duration::from_millis(100)).is_ok();
    let open = tcp_open && verify_ai_service_http(port);
    PortStatus {
        name: name.into(),
        port,
        open,
        latency_ms: if open { Some(start.elapsed().as_millis() as u64) } else { None },
    }
}

const MAX_LOCAL_HTTP_BODY_BYTES: u64 = 512 * 1024;

pub(crate) fn read_bounded_body(
    resp: ureq::http::Response<ureq::Body>,
    max_bytes: u64,
) -> Result<String, ureq::Error> {
    let mut body = resp.into_body();
    body.with_config().limit(max_bytes).read_to_string()
}

pub(crate) fn local_http_agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .max_redirects(0)
        .proxy(None)
        .build()
        .new_agent()
}

pub(crate) fn fetch_ollama_loaded() -> Result<Vec<OllamaModel>, ()> {
    let resp = local_http_agent(Duration::from_millis(220))
        .get("http://127.0.0.1:11434/api/ps")
        .call()
        .map_err(|_| ())?;
    let body = read_bounded_body(resp, MAX_LOCAL_HTTP_BODY_BYTES).map_err(|_| ())?;
    let parsed: OllamaPsResponse = serde_json::from_str(&body).map_err(|_| ())?;
    Ok(parsed.models)
}

pub(crate) fn fetch_installed_models() -> Vec<InstalledModel> {
    let Ok(resp) = local_http_agent(Duration::from_millis(220))
        .get("http://127.0.0.1:11434/api/tags")
        .call()
    else {
        return Vec::new();
    };
    let mut models = read_bounded_body(resp, MAX_LOCAL_HTTP_BODY_BYTES)
        .ok()
        .and_then(|b| serde_json::from_str::<OllamaTagsResponse>(&b).ok())
        .map(|r| r.models)
        .unwrap_or_default();
    models.sort_by_key(|a| std::cmp::Reverse(a.size));
    models
}

type InstalledModelsCacheEntry = (Instant, Vec<InstalledModel>);

static INSTALLED_MODELS_CACHE: std::sync::OnceLock<Mutex<Option<InstalledModelsCacheEntry>>> =
    std::sync::OnceLock::new();

pub(crate) fn invalidate_installed_models_cache() {
    let cache = INSTALLED_MODELS_CACHE.get_or_init(|| Mutex::new(None));
    *cache.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

pub(crate) fn fetch_installed_models_cached(force: bool) -> Vec<InstalledModel> {
    const TTL: Duration = Duration::from_secs(20);
    let cache = INSTALLED_MODELS_CACHE.get_or_init(|| Mutex::new(None));
    if !force {
        let guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((ts, ref list)) = *guard {
            if ts.elapsed() < TTL {
                return list.clone();
            }
        }
    }
    let fresh = fetch_installed_models();
    *cache.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), fresh.clone()));
    fresh
}

pub(crate) fn probe_ai_ports_parallel() -> Vec<PortStatus> {
    let targets = [
        ("Ollama", 11434u16),
        ("LM Studio", 1234),
        ("llama.cpp", 8080),
        ("Apple MLX", 8000),
        ("ComfyUI", 8188),
        ("Open WebUI", 3000),
    ];
    thread::scope(|s| {
        let handles: Vec<_> = targets
            .into_iter()
            .map(|(name, port)| s.spawn(move || probe_port(name, port)))
            .collect();
        handles
            .into_iter()
            .zip(targets)
            .map(|(h, (name, port))| {
                h.join().unwrap_or(PortStatus {
                    name: name.into(),
                    port,
                    open: false,
                    latency_ms: None,
                })
            })
            .collect()
    })
}

pub(crate) fn probe_active_ai_summary() -> (usize, bool, bool) {
    // Fast parallel TCP/HTTP probe so closed ports never stall sequentially
    let ports = thread::scope(|s| {
        let h_ollama = s.spawn(|| probe_port("Ollama", 11434));
        let h_lm = s.spawn(|| probe_port("LM Studio", 1234));
        let h_llama = s.spawn(|| probe_port("llama.cpp", 8080));
        let h_mlx = s.spawn(|| probe_port("MLX", 8000));
        let h_comfy = s.spawn(|| probe_port("ComfyUI", 8188));
        (
            h_ollama.join().map(|p| p.open).unwrap_or(false),
            h_lm.join().map(|p| p.open).unwrap_or(false),
            h_llama.join().map(|p| p.open).unwrap_or(false),
            h_mlx.join().map(|p| p.open).unwrap_or(false),
            h_comfy.join().map(|p| p.open).unwrap_or(false),
        )
    });
    let loaded_count = if ports.0 {
        fetch_ollama_loaded().map(|m| m.len()).unwrap_or(0)
    } else {
        0
    };
    let lm_active = if ports.1 {
        fetch_lm_studio_models()
            .map(|m| !m.is_empty())
            .unwrap_or(false)
    } else {
        false
    };
    let other_ai_port = ports.2 || ports.3 || ports.4;
    (loaded_count, lm_active, other_ai_port)
}

pub(crate) fn fetch_lm_studio_models() -> Option<Vec<String>> {
    let resp = local_http_agent(Duration::from_millis(180))
        .get("http://127.0.0.1:1234/v1/models")
        .call()
        .ok()?;
    let body = read_bounded_body(resp, MAX_LOCAL_HTTP_BODY_BYTES).ok()?;
    let parsed: OpenAiModelsResponse = serde_json::from_str(&body).ok()?;
    Some(parsed.data.into_iter().map(|m| m.id).collect())
}
