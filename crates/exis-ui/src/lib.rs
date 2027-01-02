#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

pub mod i18n;
pub mod model;
pub mod render;

pub use i18n::{tr, Lang};
pub use model::{
    LoadState, OnboardingScenario, TabId, UiEngineItem, UiOllamaTuning, UiPortItem, UiPrefsView,
    UiProcItem, UiRenderInput, UiSnapshotSummary,
};
pub use render::{esc_html, fmt_bytes, fmt_temp_metric, render_app, render_onboarding};

#[cfg(test)]
mod tests {
    use super::*;
    use exis_bench::{BenchBackend, BenchmarkResult};
    use exis_core::{
        AppLeftoverPlan, BatteryHealth, CacheCategoryId, CacheCategoryReport, CloudSavingsEstimate,
        ConfigDiff, DiffEntry, FitRecommendation, FitStatus, InstalledAppEntry, JournalEntry,
        LargeFileEntry, LaunchAgentItem, LeftoverItem, LegacyHelperAudit, MemoryBreakdown, Metric,
        ModelFitDiagnosis, StorageOverview, TelemetryHistory, TempSensorReading, TransactionStatus,
    };
    use exis_providers::{
        ModelFileEntry, ModelState, NormalizedModel, ProviderKind, UnifiedModelInventory,
    };

    fn sample_input(legacy_present: bool) -> UiRenderInput {
        UiRenderInput {
            lang: Lang::Tr,
            app_version: "2.6.0".into(),
            active_tab: TabId::Cockpit,
            show_onboarding: false,
            load_state: LoadState::Ready,
            snapshot: Some(UiSnapshotSummary {
                chip_name: "Apple M4".into(),
                memory: Metric::Value(MemoryBreakdown {
                    total_bytes: 16 * 1024 * 1024 * 1024,
                    used_bytes: 9 * 1024 * 1024 * 1024,
                    available_bytes: 7 * 1024 * 1024 * 1024,
                    used_pct: 56.3,
                    app_memory_bytes: 5 * 1024 * 1024 * 1024,
                    wired_bytes: 2 * 1024 * 1024 * 1024,
                    compressed_bytes: 2 * 1024 * 1024 * 1024,
                    cached_files_bytes: 4 * 1024 * 1024 * 1024,
                    swap_used_bytes: 0,
                    swap_total_bytes: 0,
                }),
                gpu_budget_bytes: Metric::Value(11 * 1024 * 1024 * 1024),
                gpu_utilization_pct: Metric::Value(14.0),
                cpu_temp_c: Metric::Value(44.2),
                gpu_temp_c: Metric::Value(41.8),
                battery: Metric::Value(BatteryHealth {
                    cycle_count: 88,
                    max_capacity_pct: 96.4,
                    current_charge_pct: 82,
                    is_charging: false,
                    external_connected: false,
                    adapter_watts: None,
                }),
                history: TelemetryHistory {
                    ram_pct: vec![52.0, 54.5, 56.3],
                    gpu_pct: vec![10.0, 12.0, 14.0],
                    cpu_temp_c: vec![43.0, 44.0, 44.2],
                },
                mem_pressure: "Normal".into(),
                ssd_avail_bytes: 120 * 1024 * 1024 * 1024,
                ssd_total_bytes: 256 * 1024 * 1024 * 1024,
                sensors: vec![TempSensorReading {
                    name: "CPU Core Average".into(),
                    category: "CPU".into(),
                    icon: "cpu".into(),
                    temp_c: Metric::Value(44.2),
                }],
                legacy_helper: LegacyHelperAudit {
                    present: legacy_present,
                    path: "/Library/Application Support/EXIS/exis-fan-helper".into(),
                    is_symlink: false,
                    is_regular_file: legacy_present,
                    is_setuid: legacy_present,
                    parent_dir_safe: true,
                    owner_uid: Some(0),
                    group_gid: Some(20),
                    mode_octal: Some("4750".into()),
                    can_restore_auto: legacy_present,
                    status_code: if legacy_present {
                        "legacy_setuid_4750".into()
                    } else {
                        "none".into()
                    },
                },
                engines: Vec::new(),
                loaded_models: Vec::new(),
                installed_ollama_models: vec!["llama3.1:8b".into()],
                top_procs: vec![UiProcItem {
                    name: "<script>alert(1)</script>".into(),
                    mem_bytes: 512 * 1024 * 1024,
                    can_close: false,
                }],
                cleanable_apps: Vec::new(),
                ports: Vec::new(),
                launch_at_login: false,
                debug_report: "OK".into(),
                updated_time_str: "03:30:00".into(),
            }),
            inventory: Some(UnifiedModelInventory {
                providers: Vec::new(),
                models: Vec::new(),
                total_disk_bytes: 0,
                unique_disk_bytes: 0,
                loaded_count: 0,
            }),
            selected_model_idx: None,
            fit_diagnosis: None,
            kv_calc_class: "8b".into(),
            kv_calc_precision: "q8_0".into(),
            storage: Some(StorageOverview {
                categories: vec![CacheCategoryReport {
                    id: CacheCategoryId::CargoCache,
                    name_tr: "Rust / Cargo İndirme Önbelleği".into(),
                    name_en: "Rust / Cargo Registry Cache".into(),
                    description_tr: "Test".into(),
                    description_en: "Test".into(),
                    paths: vec!["/tmp/cargo".into()],
                    size_bytes: 2 * 1024 * 1024 * 1024,
                    item_count: 100,
                    exists: true,
                }],
                total_cache_bytes: 2 * 1024 * 1024 * 1024,
                large_files: Vec::new(),
                total_large_files_bytes: 0,
                installed_apps: Vec::new(),
            }),
            app_leftover_plan: None,
            launch_agents: vec![LaunchAgentItem {
                label: "com.example.sync".into(),
                plist_path: "/Users/tester/Library/LaunchAgents/com.example.sync.plist".into(),
                program: "/Applications/Sync.app/Contents/MacOS/Sync".into(),
                run_at_load: true,
                disabled: false,
                is_exis: false,
            }],
            profiles: exis_core::builtin_optimization_profiles(),
            selected_profile_idx: Some(2),
            selected_bench_model: Some("llama3.1:8b".into()),
            custom_prompt: String::new(),
            bench_running: false,
            bench_before: None,
            bench_after: None,
            ollama_tuning: None,
            pending_diff: None,
            journal: Vec::new(),
            archived_journal_count: 0,
            cloud_savings: None,
            status_message: None,
            prefs: UiPrefsView::default(),
        }
    }

    #[test]
    fn six_zero_root_tabs_replace_fan_with_storage_and_enforce_strict_csp() {
        let mut inp = sample_input(false);
        for tab in TabId::ALL {
            inp.active_tab = tab;
            let html = render_app(&inp);
            assert!(
                !html.contains("onclick=")
                    && !html.contains("onchange=")
                    && !html.contains("style="),
                "strict CSP violation in rendered tab {:?}",
                tab
            );
            assert!(
                !html.contains("<script>alert(1)</script>"),
                "XSS payload must be HTML-escaped"
            );
        }
        let html = render_app(&sample_input(false));
        let p0 = html.find(">Genel Bakış<").expect("Genel Bakış");
        let p1 = html.find(">Modeller<").expect("Modeller");
        let p2 = html.find(">Temizlik<").expect("Temizlik");
        let p3 = html.find(">Yapay Zeka<").expect("Yapay Zeka");
        let p4 = html.find(">Sistem<").expect("Sistem");
        let p5 = html.find(">Tanı<").expect("Tanı");
        assert!(p0 < p1 && p1 < p2 && p2 < p3 && p3 < p4 && p4 < p5);
        assert!(html.contains("sparkline"));
        assert!(html.contains("acc-group"));
        assert!(html.contains("96.4%"));
    }

    #[test]
    fn storage_system_and_models_tabs_render_new_flagship_features() {
        let mut st = sample_input(false);
        st.active_tab = TabId::Storage;
        let h_st = render_app(&st);
        assert!(h_st.contains("Rust / Cargo İndirme Önbelleği"));
        assert!(h_st.contains("plan-trash-paths"));
        assert!(h_st.contains("data-acc=\"st-uninstall\""));

        st.active_tab = TabId::System;
        let h_sys = render_app(&st);
        assert!(h_sys.contains("com.example.sync"));
        assert!(h_sys.contains("toggle-launch-agent"));
        assert!(h_sys.contains("data-acc=\"sys-backups\""));

        st.active_tab = TabId::Models;
        let h_md = render_app(&st);
        assert!(h_md.contains("MLX 4-bit"));
        assert!(h_md.contains("kv-calc-class"));
        assert!(h_md.contains("data-acc=\"mod-paths\""));
        assert!(h_md.contains("data-acc=\"mod-calc\""));
    }

    #[test]
    fn onboarding_prioritizes_legacy_helper_security_alert_first() {
        let mut inp = sample_input(true);
        inp.show_onboarding = true;
        assert_eq!(
            inp.onboarding_scenario(),
            OnboardingScenario::LegacyHelperFound
        );
        let html = render_app(&inp);
        assert!(html.contains("Eski fan yardımcısı tespit edildi"));
        assert!(html.contains("open-remove-helper-modal"));
    }

    #[test]
    fn loading_and_error_states_render_cleanly_in_tr_and_en() {
        for lang in [Lang::Tr, Lang::En] {
            let mut loading = sample_input(false);
            loading.lang = lang;
            loading.load_state = LoadState::Loading;
            let h_load = render_app(&loading);
            assert!(h_load.contains("skeleton-line"));

            let mut err = sample_input(false);
            err.lang = lang;
            err.load_state = LoadState::Error("host_statistics64 failed".into());
            let h_err = render_app(&err);
            assert!(h_err.contains("host_statistics64 failed"));
            assert!(h_err.contains("data-action=\"refresh\""));
        }
    }

    fn assert_strict_csp(html: &str, context: &str) {
        let lower = html.to_ascii_lowercase();
        assert!(
            !lower.contains("style="),
            "inline style= attribute leaked in {context}"
        );
        let bytes = lower.as_bytes();
        let mut i = 0;
        while i + 3 < bytes.len() {
            let boundary =
                i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'-');
            if boundary && bytes[i] == b'o' && bytes[i + 1] == b'n' {
                let mut j = i + 2;
                while j < bytes.len() && bytes[j].is_ascii_alphabetic() {
                    j += 1;
                }
                if j > i + 2 {
                    let mut k = j;
                    while k < bytes.len() && bytes[k].is_ascii_whitespace() {
                        k += 1;
                    }
                    if k < bytes.len() && bytes[k] == b'=' {
                        panic!(
                            "inline event handler '{}' leaked in {context}",
                            &lower[i..=k]
                        );
                    }
                }
            }
            i += 1;
        }
    }

    fn assert_no_turkish_leaks(html: &str, context: &str) {
        const TR_CHARS: &[char] = &['ç', 'ğ', 'ı', 'ö', 'ş', 'ü', 'Ç', 'Ğ', 'İ', 'Ö', 'Ş', 'Ü'];
        for ch in TR_CHARS {
            assert!(
                !html.contains(*ch),
                "Turkish character '{ch}' leaked in English render ({context}): snippet near match: {:?}",
                html.find(*ch).map(|idx| {
                    let start = idx.saturating_sub(40);
                    let end = (idx + 40).min(html.len());
                    &html[start..end]
                })
            );
        }
        const FORBIDDEN_TR_TOKENS: &[&str] = &[
            " izin ",
            "tok/sn",
            "(yok)",
            "(kaldır)",
            "Uyarı",
            "Kritik",
            "Bilinmiyor",
            "belirtilmemiş",
            "Uygulama Seç",
            "KV Sıkıştırma",
            "Hazır Tutma",
            "Açık Model",
            "Eşzamanlı İstek",
            "Test Modeli",
            "Sürücüleri",
            "sen-Sistem",
            "Genel Bakış",
            "Modeller",
            "Temizlik",
            "Yapay Zeka",
            "Sistem",
        ];
        for tok in FORBIDDEN_TR_TOKENS {
            assert!(
                !html.contains(tok),
                "Turkish token '{tok}' leaked in English render ({context})"
            );
        }
    }

    fn sample_benchmark(model: &str, tps: f64, ttft: u64) -> BenchmarkResult {
        BenchmarkResult {
            model: model.into(),
            backend: BenchBackend::Ollama,
            gen_tokens_per_sec: Metric::Value(tps),
            prompt_eval_tokens_per_sec: Metric::Value(180.0),
            load_duration_ms: Metric::Value(320),
            ttft_ms: Metric::Value(ttft),
            prompt_tokens: 48,
            eval_tokens: 96,
            wall_time_ms: 2100,
            gpu_offload_pct: Metric::Value(100.0),
            swap_before_bytes: 0,
            swap_after_bytes: 0,
            swap_delta_bytes: 0,
            mem_pressure_after: "Normal".into(),
            cpu_temp_before_c: Metric::Value(44.0),
            cpu_temp_after_c: Metric::Value(49.5),
            thermal_delta_c: Metric::Value(5.5),
            response_preview: "Apple Silicon unified memory shares bandwidth between CPU and GPU."
                .into(),
            advice: Vec::new(),
        }
    }

    #[test]
    fn english_mode_renders_all_tabs_and_onboarding_with_zero_turkish_leaks_and_strict_csp() {
        let mut inp = sample_input(true);
        inp.lang = Lang::En;

        if let Some(ref mut snap) = inp.snapshot {
            snap.mem_pressure = "Uyarı".into();
            snap.sensors = vec![
                TempSensorReading {
                    name: "CPU Core Average".into(),
                    category: "CPU".into(),
                    icon: "cpu".into(),
                    temp_c: Metric::Value(48.5),
                },
                TempSensorReading {
                    name: "GPU Cluster Average".into(),
                    category: "GPU".into(),
                    icon: "gpu".into(),
                    temp_c: Metric::Value(45.2),
                },
                TempSensorReading {
                    name: "SoC / Unified Memory".into(),
                    category: "Sistem".into(),
                    icon: "chip".into(),
                    temp_c: Metric::Value(43.0),
                },
                TempSensorReading {
                    name: "NAND / SSD".into(),
                    category: "Disk Sürücüleri".into(),
                    icon: "ssd".into(),
                    temp_c: Metric::Value(39.4),
                },
            ];
            snap.engines = vec![UiEngineItem {
                name: "Ollama".into(),
                detail: "1 active".into(),
                active: true,
            }];
            snap.loaded_models = vec![("llama3.1:8b".into(), 4_900_000_000)];
            snap.ports = vec![
                UiPortItem {
                    name: "Ollama".into(),
                    port: 11434,
                    open: true,
                    latency_ms: 4,
                },
                UiPortItem {
                    name: "LM Studio".into(),
                    port: 1234,
                    open: false,
                    latency_ms: 0,
                },
            ];
        }

        inp.inventory = Some(UnifiedModelInventory {
            providers: Vec::new(),
            models: vec![NormalizedModel {
                id: "llama3.1:8b".into(),
                name: "llama3.1:8b".into(),
                provider: ProviderKind::Ollama,
                provider_label: "Ollama".into(),
                state: ModelState::Loaded,
                total_size_bytes: 4_900_000_000,
                shared_size_bytes: 1_200_000_000,
                net_reclaimable_bytes: 3_700_000_000,
                vram_bytes: Some(4_900_000_000),
                quantization: Some("Q4_K_M".into()),
                last_used_epoch: None,
                primary_path: Some("/Users/tester/.ollama/models/blobs/sha256-abc".into()),
                symlink_target: None,
                files: vec![ModelFileEntry {
                    path: "/Users/tester/.ollama/models/blobs/sha256-abc".into(),
                    size_bytes: 4_900_000_000,
                    is_symlink: false,
                    symlink_target: None,
                    is_shared_blob: false,
                    shared_with: Vec::new(),
                }],
                metadata: None,
                can_unload: true,
                can_delete: true,
                read_only_endpoint: None,
            }],
            total_disk_bytes: 4_900_000_000,
            unique_disk_bytes: 4_900_000_000,
            loaded_count: 1,
        });
        inp.selected_model_idx = Some(0);
        inp.fit_diagnosis = Some(ModelFitDiagnosis {
            model_name: "llama3.1:8b".into(),
            status: FitStatus::Comfortable,
            weights_bytes: 4_900_000_000,
            kv_cache_bytes: 512 * 1024 * 1024,
            runtime_overhead_bytes: 640 * 1024 * 1024,
            total_required_bytes: 6_100_000_000,
            effective_budget_bytes: 11 * 1024 * 1024 * 1024,
            gpu_budget_bytes: 11 * 1024 * 1024 * 1024,
            headroom_bytes: 4_900_000_000,
            gpu_utilization_ratio_pct: 54.0,
            reason_tr: "Rahat çalışır.".into(),
            reason_en: "Fits comfortably inside Metal GPU working set.".into(),
            single_recommendation: Some(FitRecommendation {
                action_id: "enable_kv_q8".into(),
                title_tr: "q8_0 aç".into(),
                title_en: "Enable q8_0 KV cache".into(),
                estimated_savings_bytes: 256 * 1024 * 1024,
            }),
        });

        inp.storage = Some(StorageOverview {
            categories: vec![CacheCategoryReport {
                id: CacheCategoryId::CargoCache,
                name_tr: "Rust / Cargo İndirme Önbelleği".into(),
                name_en: "Rust / Cargo Registry Cache".into(),
                description_tr: "Önbellek".into(),
                description_en: "Downloaded crate archives".into(),
                paths: vec!["/Users/tester/.cargo/registry/cache".into()],
                size_bytes: 2 * 1024 * 1024 * 1024,
                item_count: 100,
                exists: true,
            }],
            total_cache_bytes: 2 * 1024 * 1024 * 1024,
            large_files: vec![LargeFileEntry {
                name: "archive.dmg".into(),
                path: "/Users/tester/Downloads/archive.dmg".into(),
                folder_label: "Downloads".into(),
                size_bytes: 900 * 1024 * 1024,
                modified_epoch: None,
            }],
            total_large_files_bytes: 900 * 1024 * 1024,
            installed_apps: vec![InstalledAppEntry {
                name: "ExampleApp".into(),
                bundle_id: Some("com.example.app".into()),
                app_path: "/Applications/ExampleApp.app".into(),
                app_size_bytes: 120 * 1024 * 1024,
            }],
        });
        inp.app_leftover_plan = Some(AppLeftoverPlan {
            app_name: "ExampleApp".into(),
            bundle_id: Some("com.example.app".into()),
            app_path: "/Applications/ExampleApp.app".into(),
            leftovers: vec![LeftoverItem {
                location_label: "Caches".into(),
                path: "/Users/tester/Library/Caches/com.example.app".into(),
                size_bytes: 64 * 1024 * 1024,
            }],
            total_reclaimable_bytes: 64 * 1024 * 1024,
        });

        inp.ollama_tuning = Some(UiOllamaTuning {
            flash_attention: true,
            kv_cache_type: "q8_0".into(),
            keep_alive: "5m".into(),
            max_loaded_models: "1".into(),
            num_parallel: "1".into(),
            has_plist_backup: true,
        });
        inp.pending_diff = Some(ConfigDiff {
            target_path: "/Users/tester/Library/LaunchAgents/com.ollama.serve.plist".into(),
            summary: "Ollama optimization".into(),
            entries: vec![
                DiffEntry {
                    key: "OLLAMA_KV_CACHE_TYPE".into(),
                    old_value: None,
                    new_value: Some("q8_0".into()),
                },
                DiffEntry {
                    key: "OLLAMA_LEGACY_FLAG".into(),
                    old_value: Some("1".into()),
                    new_value: None,
                },
            ],
        });
        inp.bench_before = Some(sample_benchmark("llama3.1:8b", 38.4, 410));
        inp.bench_after = Some(sample_benchmark("llama3.1:8b", 46.2, 290));
        inp.cloud_savings = Some(CloudSavingsEstimate {
            total_local_tokens: 144,
            estimated_cloud_equivalent_usd: 0.02,
            input_cost_usd: 0.01,
            output_cost_usd: 0.01,
            offline_disclaimer_tr: "Tahmin".into(),
            offline_disclaimer_en: "Offline estimate".into(),
        });
        inp.journal = vec![JournalEntry {
            tx_id: "tx-001".into(),
            timestamp_epoch: 1_700_000_000,
            target_path: "/Users/tester/Library/LaunchAgents/com.ollama.serve.plist".into(),
            summary: "Applied Balanced Ollama profile".into(),
            pre_existed: true,
            pre_mode: None,
            pre_sha256: Some("abc".into()),
            post_sha256: "def".into(),
            backup_file: Some("tx-001.bak".into()),
            diff: vec![DiffEntry {
                key: "OLLAMA_KV_CACHE_TYPE".into(),
                old_value: Some("f16".into()),
                new_value: Some("q8_0".into()),
            }],
            status: TransactionStatus::Applied,
            note: None,
        }];
        inp.archived_journal_count = 2;
        inp.launch_agents = vec![
            LaunchAgentItem {
                label: "com.example.sync".into(),
                plist_path: "/Users/tester/Library/LaunchAgents/com.example.sync.plist".into(),
                program: "/Applications/Sync.app/Contents/MacOS/Sync".into(),
                run_at_load: true,
                disabled: false,
                is_exis: false,
            },
            LaunchAgentItem {
                label: "com.example.empty".into(),
                plist_path: "/Users/tester/Library/LaunchAgents/com.example.empty.plist".into(),
                program: String::new(),
                run_at_load: false,
                disabled: true,
                is_exis: false,
            },
            LaunchAgentItem {
                label: "com.example.legacy".into(),
                plist_path: "/Users/tester/Library/LaunchAgents/com.example.legacy.plist".into(),
                program: "(belirtilmemiş)".into(),
                run_at_load: true,
                disabled: false,
                is_exis: false,
            },
        ];

        // 1. Render all 6 tabs in English and assert zero Turkish leaks + strict CSP + key English copy
        for tab in TabId::ALL {
            inp.active_tab = tab;
            let ctx = format!("tab={tab:?}");
            let html = render_app(&inp);
            assert_strict_csp(&html, &ctx);
            assert_no_turkish_leaks(&html, &ctx);
            assert!(html.contains("perm 4750"), "expected 'perm 4750' in {ctx}");

            match tab {
                TabId::Cockpit => {
                    assert!(html.contains(">Warning<"));
                    assert!(html.contains("data-acc=\"sen-system\""));
                    assert!(html.contains("data-acc=\"sen-storage\""));
                }
                TabId::Storage => {
                    assert!(html.contains("aria-label=\"Select Application\""));
                }
                TabId::Tuning => {
                    assert!(html.contains("(none)"));
                    assert!(html.contains("(remove)"));
                    assert!(html.contains("tok/s"));
                    assert!(html.contains("tokens)"));
                    assert!(html.contains("aria-label=\"KV Cache Compression\""));
                    assert!(html.contains("aria-label=\"Keep Model Loaded For\""));
                    assert!(html.contains("aria-label=\"Max Simultaneously Loaded Models\""));
                    assert!(html.contains("aria-label=\"Concurrent Request Slots\""));
                    assert!(html.contains("aria-label=\"Benchmark Model\""));
                }
                TabId::System => {
                    assert!(html.contains("Not specified"));
                    assert!(html.contains("Language: English"));
                }
                TabId::Models | TabId::Debug => {}
            }
        }

        // 2. Also cover baseline-only and after-only benchmark render branches in English
        inp.active_tab = TabId::Tuning;
        inp.bench_after = None;
        let h_before_only = render_app(&inp);
        assert_strict_csp(&h_before_only, "tuning-before-only");
        assert_no_turkish_leaks(&h_before_only, "tuning-before-only");
        assert!(h_before_only.contains("38.4 tok/s"));

        inp.bench_before = None;
        inp.bench_after = Some(sample_benchmark("llama3.1:8b", 46.2, 290));
        let h_after_only = render_app(&inp);
        assert_strict_csp(&h_after_only, "tuning-after-only");
        assert_no_turkish_leaks(&h_after_only, "tuning-after-only");
        assert!(h_after_only.contains("46.2 tok/s"));

        // 3. Cover all memory pressure backend string mappings in English
        inp.active_tab = TabId::Cockpit;
        for (raw, expected) in [
            ("Normal", "Normal"),
            ("Uyarı", "Warning"),
            ("Kritik", "Critical"),
            ("Bilinmiyor", "Unknown"),
        ] {
            if let Some(ref mut snap) = inp.snapshot {
                snap.mem_pressure = raw.into();
            }
            let h = render_app(&inp);
            assert_no_turkish_leaks(&h, &format!("mem_pressure={raw}"));
            assert!(
                h.contains(&format!(">{expected}<")),
                "expected English mem_pressure '{expected}' for raw '{raw}'"
            );
        }

        // 4. Cover all 3 onboarding scenarios in English
        inp.show_onboarding = true;
        let h_ob_legacy = render_app(&inp);
        assert_strict_csp(&h_ob_legacy, "onboarding-legacy");
        assert_no_turkish_leaks(&h_ob_legacy, "onboarding-legacy");

        if let Some(ref mut snap) = inp.snapshot {
            snap.legacy_helper.present = false;
        }
        let h_ob_models = render_app(&inp);
        assert_strict_csp(&h_ob_models, "onboarding-models");
        assert_no_turkish_leaks(&h_ob_models, "onboarding-models");

        inp.inventory = None;
        let h_ob_clean = render_app(&inp);
        assert_strict_csp(&h_ob_clean, "onboarding-clean");
        assert_no_turkish_leaks(&h_ob_clean, "onboarding-clean");

        // 5. Verify TR renders "Belirtilmemiş" cleanly for empty/(belirtilmemiş) LaunchAgent program
        inp.show_onboarding = false;
        inp.lang = Lang::Tr;
        inp.active_tab = TabId::System;
        let h_sys_tr = render_app(&inp);
        assert_strict_csp(&h_sys_tr, "system-tr");
        assert!(h_sys_tr.contains(">Belirtilmemiş<"));
        assert!(!h_sys_tr.contains("(belirtilmemiş)"));
    }
}
