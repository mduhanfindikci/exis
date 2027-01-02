// Thin CSP-strict Tauri DOM bridge for EXIS.
// All view rendering, localization (TR/EN), onboarding, fit diagnosis, sparklines, and formatting
// live in pure Rust (`crates/exis-ui`, `crates/exis-core`, `crates/exis-providers`, `crates/exis-bench`).
(function () {
  'use strict';

  const invoke = window.__TAURI__.core.invoke;
  const listen = window.__TAURI__.event.listen;
  const TABS = ['cockpit', 'models', 'storage', 'tuning', 'system', 'debug'];

  const I18N = {
    tr: {
      btn_cancel: 'Vazgeç',
      clean_title: 'Belleği Rahatlat',
      clean_desc: 'Kapatmak istediğin uygulamaları seç. Başlangıçta hiçbiri seçili değildir.',
      clean_unload_lbl: 'Bellekteki açık yapay zeka modellerini de kapat',
      clean_confirm: 'Seçilenleri Kapat',
      clean_empty: 'Kapatılabilecek arka plan uygulaması bulunamadı.',
      helper_title: 'Eski Fan Yardımcısını Kaldır',
      helper_desc: 'Eski setuid yardımcı dosyası kaldırılacak. Güvenli ise öncelikle tüm fanlar macOS Otomatik moduna döndürülür.',
      helper_confirm: 'Onayla ve Kaldır',
      helper_kind_file: 'dosya',
      helper_kind_symlink: 'SYMLINK',
      delete_title: 'Model Silme Onayı',
      delete_title_trash: 'Modeli Çöp Sepeti\'ne Taşı',
      delete_second_lbl: 'Kalıcı silmeyi ikinci kez onaylıyorum (diğer modellerin kullandığı ortak dosyalar korunur)',
      delete_confirm: 'Onayla ve Sil',
      delete_confirm_trash: 'Çöp Sepeti\'ne Taşı',
      delete_reclaim: '{name} ({provider}) · Açılacak net alan: {size}',
      delete_shared_title: 'Korunan ortak dosyalar ({count}):',
      uninstall_title: 'EXIS\'i Tamamen Kaldır',
      uninstall_desc: 'Yalnızca EXIS dosyaları temizlenir. Kendi modellerin ve Ollama/LM Studio kurulumların korunur.',
      uninstall_restore_lbl: 'Değiştirilen ayarları ilk haline döndür',
      uninstall_remove_app_lbl: 'EXIS uygulamasını da Çöp Sepeti\'ne taşı',
      uninstall_confirm: 'Onayla ve Kaldır',
      uninstall_missing: 'yok',
      uninstall_preserved: 'Korunur:',
      trash_title: 'Çöp Sepeti\'ne Taşı',
      trash_desc: 'Bu öğeler kalıcı olarak silinmez, yalnızca macOS Çöp Sepeti\'ne taşınır.',
      trash_confirm: 'Çöp Sepeti\'ne Taşı',
      status_scanning_storage: 'Önbellekler ve dosyalar taranıyor...',
      status_scan_done: 'Tarama tamamlandı · {size} önbellek bulundu.',
      status_trashed: '{count} öğe Çöp Sepeti\'ne taşındı ({size} açıldı).',
      status_trash_none: 'Taşınacak uygun öğe bulunamadı.',
      status_agent_enabled: '{label} etkinleştirildi.',
      status_agent_disabled: '{label} devre dışı bırakıldı.',
      status_copied: 'Panoya kopyalandı.',
      status_report_copied: 'Teşhis raporu kopyalandı.',
      status_unloaded: '{count} model bellekten kapatıldı.',
      status_no_loaded: 'Bellekte açık model bulunmuyor.',
      status_ram_freed: '+{size} RAM açıldı.',
      status_fans_auto: 'Fanlar macOS Otomatik moduna döndürüldü.',
      status_helper_removed: 'Eski fan yardımcısı kaldırıldı.',
      status_applying_profile: 'Profil uygulanıyor, Ollama yeniden başlatılıyor...',
      status_profile_applied: 'Ayarlar yedeklenerek uygulandı.',
      status_saving_manual: 'Manuel Ollama ayarları kaydediliyor...',
      status_manual_applied: 'Manuel ayarlar uygulandı ve geri alma noktası kaydedildi.',
      status_ollama_start: 'Ollama servisi başlatılıyor...',
      status_ollama_restart: 'Ollama servisi yeniden başlatılıyor...',
      status_ollama_stop: 'Ollama servisi durduruluyor...',
      status_ollama_action: 'Ollama servisi ({action})...',
      status_archive_pruned: '{count} eski arşiv kaydı temizlendi.',
      status_bench_no_model: 'Test için kurulu Ollama modeli bulunamadı.',
      status_bench_running: 'Hız testi çalışıyor ({model})... Bu işlem 5–20 saniye sürebilir.',
      status_bench_baseline: 'İlk ölçüm tamamlandı. Şimdi bir profil seçip testi yineleyebilirsin.',
      status_bench_compared: 'Karşılaştırma ölçümü tamamlandı.',
      status_bench_reset: 'Hız testi sonuçları sıfırlandı.',
      status_tx_undone: 'Son değişiklik geri alındı.',
      status_tx_restored: 'Seçili yedeğe geri dönüldü.',
      status_tx_restored_all: 'Tüm ayarlar ilk haline döndürüldü.',
      status_uninstalled: 'Temizlendi: {count} öğe.'
    },
    en: {
      btn_cancel: 'Cancel',
      clean_title: 'Free Memory',
      clean_desc: 'Choose the apps you want to quit. None are selected by default.',
      clean_unload_lbl: 'Also unload running AI models from memory',
      clean_confirm: 'Quit Selected',
      clean_empty: 'No closable background apps found.',
      helper_title: 'Remove Legacy Fan Helper',
      helper_desc: 'The legacy setuid helper binary will be removed. If safe, all fans are restored to macOS Automatic mode first.',
      helper_confirm: 'Confirm & Remove',
      helper_kind_file: 'file',
      helper_kind_symlink: 'SYMLINK',
      delete_title: 'Confirm Model Deletion',
      delete_title_trash: 'Move Model to Trash',
      delete_second_lbl: 'I confirm permanent deletion (shared blobs used by other models are preserved)',
      delete_confirm: 'Confirm & Delete',
      delete_confirm_trash: 'Move to Trash',
      delete_reclaim: '{name} ({provider}) · Net space reclaimed: {size}',
      delete_shared_title: 'Preserved shared files ({count}):',
      uninstall_title: 'Completely Uninstall EXIS',
      uninstall_desc: 'Only EXIS files are removed. Your AI models and Ollama/LM Studio installations stay untouched.',
      uninstall_restore_lbl: 'Restore modified settings to their original state',
      uninstall_remove_app_lbl: 'Also move the EXIS app to Trash',
      uninstall_confirm: 'Confirm & Uninstall',
      uninstall_missing: 'not present',
      uninstall_preserved: 'Preserved:',
      trash_title: 'Move to Trash',
      trash_desc: 'These items are not permanently deleted; they are only moved to macOS Trash.',
      trash_confirm: 'Move to Trash',
      status_scanning_storage: 'Scanning caches and files...',
      status_scan_done: 'Scan complete · {size} in caches found.',
      status_trashed: 'Moved {count} item(s) to Trash ({size} reclaimed).',
      status_trash_none: 'No eligible items found to move to Trash.',
      status_agent_enabled: '{label} enabled.',
      status_agent_disabled: '{label} disabled.',
      status_copied: 'Copied to clipboard.',
      status_report_copied: 'Diagnostic report copied.',
      status_unloaded: 'Unloaded {count} model(s) from memory.',
      status_no_loaded: 'No models are currently loaded in memory.',
      status_ram_freed: 'Freed +{size} of memory.',
      status_fans_auto: 'Fans restored to macOS Automatic mode.',
      status_helper_removed: 'Legacy fan helper removed.',
      status_applying_profile: 'Applying profile and restarting Ollama...',
      status_profile_applied: 'Settings backed up and applied.',
      status_saving_manual: 'Saving custom Ollama settings...',
      status_manual_applied: 'Custom settings applied and rollback point saved.',
      status_ollama_start: 'Starting Ollama service...',
      status_ollama_restart: 'Restarting Ollama service...',
      status_ollama_stop: 'Stopping Ollama service...',
      status_ollama_action: 'Ollama service ({action})...',
      status_archive_pruned: 'Cleared {count} archived record(s).',
      status_bench_no_model: 'No installed Ollama model found to benchmark.',
      status_bench_running: 'Running speed benchmark ({model})... This may take 5–20 seconds.',
      status_bench_baseline: 'Baseline complete. Select a profile above and re-measure to compare.',
      status_bench_compared: 'Comparison benchmark complete.',
      status_bench_reset: 'Benchmark results reset.',
      status_tx_undone: 'Last change reverted.',
      status_tx_restored: 'Restored selected backup.',
      status_tx_restored_all: 'All settings restored to original state.',
      status_uninstalled: 'Removed {count} item(s).'
    }
  };

  let cfg = null;
  let lastSnap = null;
  let inventory = null;
  let storageOverview = null;
  let appLeftoverPlan = null;
  let selectedLeftoverApp = null;
  let launchAgents = null;
  let pendingTrashPaths = [];
  let activeTab = 'cockpit';
  let showOnboarding = false;
  let selectedModelIdx = null;
  let fitDiagnosis = null;
  let kvCalcClass = '8b';
  let kvCalcPrecision = 'q8_0';
  let selectedProfileIdx = null;
  let selectedBenchModel = null;
  let customPrompt = '';
  let benchRunning = false;
  let benchBefore = null;
  let benchAfter = null;
  let pendingDiff = null;
  let pendingProfileTuning = null;
  let pendingDelete = null;
  let statusMessage = null;
  let refreshTimer = null;
  let lastFocused = null;
  let renderSeq = 0;
  let themeMode = localStorage.getItem('exis_theme') || 'system';
  const openAccordions = new Set();

  const $ = (id) => document.getElementById(id);

  function currentLang() {
    return cfg && String(cfg.lang || '').trim().toLowerCase() === 'en' ? 'en' : 'tr';
  }

  function t(key, params) {
    const dict = I18N[currentLang()] || I18N.tr;
    let out = dict[key] ?? I18N.tr[key] ?? key;
    if (params) {
      for (const [k, v] of Object.entries(params)) {
        out = out.replaceAll(`{${k}}`, String(v ?? ''));
      }
    }
    return out;
  }

  function applyModalTranslations() {
    document.querySelectorAll('[data-i18n]').forEach((el) => {
      const key = el.dataset.i18n;
      if (key) el.textContent = t(key);
    });
  }

  function syncLocale() {
    const lang = currentLang();
    document.documentElement.lang = lang;
    applyModalTranslations();
  }

  function esc(s) {
    return String(s ?? '').replace(/[&<>"']/g, (c) => ({
      '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;'
    }[c]));
  }

  function fmtBytes(b) {
    const n = Number(b) || 0;
    if (n >= 1073741824) return `${(n / 1073741824).toFixed(2)} GB`;
    if (n >= 1048576) return `${Math.round(n / 1048576)} MB`;
    if (n >= 1024) return `${Math.round(n / 1024)} KB`;
    return `${n} B`;
  }

  function applyTheme(mode) {
    themeMode = mode;
    localStorage.setItem('exis_theme', mode);
    if (mode === 'light' || mode === 'dark') {
      document.documentElement.setAttribute('data-theme', mode);
    } else {
      document.documentElement.removeAttribute('data-theme');
    }
  }

  function flashStatus(msg) {
    statusMessage = msg;
    renderView(false);
    setTimeout(() => {
      if (statusMessage === msg) {
        statusMessage = null;
        renderView(false);
      }
    }, 5000);
  }

  function openModal(id) {
    const modal = $(id);
    if (!modal) return;
    lastFocused = document.activeElement;
    modal.classList.add('open');
    const focusTarget = modal.querySelector('[data-action="close-modals"], button, input');
    if (focusTarget && typeof focusTarget.focus === 'function') {
      focusTarget.focus();
    }
  }

  function closeModals() {
    const openList = document.querySelectorAll('.modal-backdrop.open');
    if (!openList.length) return false;
    openList.forEach((m) => m.classList.remove('open'));
    if (lastFocused && typeof lastFocused.focus === 'function') {
      lastFocused.focus();
      lastFocused = null;
    }
    return true;
  }

  function isEditableElement(el) {
    if (!el) return false;
    const tag = el.tagName;
    return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || Boolean(el.isContentEditable);
  }

  function syncAccordionStateBeforePatch() {
    document.querySelectorAll('details[data-acc]').forEach((d) => {
      const key = d.dataset.acc;
      if (!key) return;
      if (d.open) openAccordions.add(key);
      else openAccordions.delete(key);
    });
  }

  function restoreAccordionStateAfterPatch() {
    document.querySelectorAll('details[data-acc]').forEach((d) => {
      const key = d.dataset.acc;
      if (key && openAccordions.has(key)) {
        d.setAttribute('open', '');
      }
    });
    const appSel = $('appLeftoverSelect');
    if (appSel && selectedLeftoverApp) {
      appSel.value = selectedLeftoverApp;
    }
  }

  async function renderView(forceRefresh = false, loading = false, errorMessage = null) {
    const root = $('exis-root');
    if (!root) return;
    const seq = ++renderSeq;

    try {
      const res = await invoke('render_exis_ui', {
        req: {
          active_tab: activeTab,
          show_onboarding: showOnboarding,
          loading,
          error_message: errorMessage,
          selected_model_idx: selectedModelIdx,
          inventory,
          fit_diagnosis: fitDiagnosis,
          kv_calc_class: kvCalcClass,
          kv_calc_precision: kvCalcPrecision,
          storage: storageOverview,
          app_leftover_plan: appLeftoverPlan,
          launch_agents: launchAgents || [],
          selected_profile_idx: selectedProfileIdx,
          selected_bench_model: selectedBenchModel,
          custom_prompt: customPrompt,
          bench_running: benchRunning,
          bench_before: benchBefore,
          bench_after: benchAfter,
          pending_diff: pendingDiff,
          status_message: statusMessage,
          theme: themeMode,
          force_refresh: forceRefresh
        }
      });
      if (seq !== renderSeq) return;
      syncAccordionStateBeforePatch();
      const prevScroll = document.querySelector('.content')?.scrollTop || 0;
      lastSnap = res.snapshot;
      if (!selectedBenchModel && lastSnap?.installed_models?.length) {
        selectedBenchModel = lastSnap.installed_models[0].name;
      }
      root.setAttribute('aria-busy', loading ? 'true' : 'false');
      root.innerHTML = res.html;
      restoreAccordionStateAfterPatch();
      const contentEl = document.querySelector('.content');
      if (contentEl && prevScroll > 0) contentEl.scrollTop = prevScroll;
    } catch (err) {
      if (seq !== renderSeq) return;
      root.setAttribute('aria-busy', 'false');
      root.textContent = String(err);
    }
  }

  async function refreshInventory() {
    try {
      inventory = await invoke('get_unified_models');
    } catch (err) {
      flashStatus(String(err));
    }
    await renderView(false);
  }

  async function refreshStorage() {
    flashStatus(t('status_scanning_storage'));
    try {
      storageOverview = await invoke('scan_storage_overview');
      statusMessage = t('status_scan_done', { size: fmtBytes(storageOverview.total_cache_bytes) });
    } catch (err) {
      statusMessage = String(err);
    }
    await renderView(false);
  }

  async function refreshLaunchAgents() {
    try {
      launchAgents = await invoke('list_launch_agents');
    } catch (err) {
      flashStatus(String(err));
    }
    await renderView(false);
  }

  function scheduleRefresh() {
    if (refreshTimer) clearInterval(refreshTimer);
    const secs = Math.max(2, Number(cfg?.refresh_secs || 3));
    refreshTimer = setInterval(() => {
      const editing = isEditableElement(document.activeElement);
      if (!document.hidden && !editing && !benchRunning && !document.querySelector('.modal-backdrop.open')) {
        renderView(false);
      }
    }, secs * 1000);
  }

  function openCleanModal() {
    if (!lastSnap) return;
    applyModalTranslations();
    const list = $('cleanModalList');
    if (list) {
      const apps = lastSnap.cleanable_apps || [];
      list.innerHTML = apps.length
        ? apps.map((a) => `<label class="kv-row"><span><input type="checkbox" class="clean-app-chk" value="${esc(a.name)}" /> <strong>${esc(a.name)}</strong></span><span class="muted tabular">${fmtBytes(a.mem_bytes)}</span></label>`).join('')
        : `<div class="muted">${esc(t('clean_empty'))}</div>`;
    }
    const chk = $('cleanUnloadModels');
    if (chk) chk.checked = false;
    openModal('cleanModal');
  }

  function openRemoveHelperModal() {
    const audit = lastSnap?.legacy_fan_helper;
    if (!audit || !audit.present) return;
    applyModalTranslations();
    const box = $('removeHelperDetails');
    if (box) {
      const kind = audit.is_symlink ? t('helper_kind_symlink') : t('helper_kind_file');
      box.innerHTML = `<div><code class="path">${esc(audit.path)}</code></div><div class="muted">uid:${esc(audit.owner_uid)} · mode:${esc(audit.mode_octal)} · ${esc(kind)}</div>`;
    }
    openModal('removeHelperModal');
  }

  function openStorageTrashModal(rawArg) {
    const paths = String(rawArg || '').split('\n').map((s) => s.trim()).filter(Boolean);
    if (!paths.length) return;
    applyModalTranslations();
    pendingTrashPaths = paths;
    const box = $('storageTrashList');
    if (box) {
      box.innerHTML = paths.map((p) => `<div><code class="path">${esc(p)}</code></div>`).join('');
    }
    openModal('storageTrashModal');
  }

  async function openModelDeleteModal(idx, mode) {
    const m = inventory?.models?.[Number(idx)];
    if (!m) return;
    applyModalTranslations();
    try {
      const plan = await invoke('plan_model_delete', { provider: m.provider, modelId: m.id, mode });
      pendingDelete = { provider: m.provider, modelId: m.id, mode };
      const title = $('modelDeleteTitle');
      if (title) title.textContent = mode === 'safe' ? t('delete_title_trash') : t('delete_title');
      const confirmBtn = $('modelDeleteConfirmBtn');
      if (confirmBtn) confirmBtn.textContent = mode === 'safe' ? t('delete_confirm_trash') : t('delete_confirm');
      const desc = $('modelDeleteDesc');
      if (desc) {
        desc.textContent = t('delete_reclaim', {
          name: m.name,
          provider: m.provider_label,
          size: fmtBytes(plan.net_reclaimable_bytes)
        });
      }
      const box = $('modelDeletePlanBox');
      if (box) {
        const rmHtml = (plan.files_to_remove || []).slice(0, 8).map((f) => `<div><code class="path">${esc(f.path)}</code> (${fmtBytes(f.size_bytes)})</div>`).join('');
        const keepHtml = (plan.shared_files_preserved || []).length
          ? `<div class="mt-8"><strong>${esc(t('delete_shared_title', { count: plan.shared_files_preserved.length }))}</strong>${plan.shared_files_preserved.slice(0, 6).map((s) => `<div class="muted"><code class="path">${esc(s.path)}</code> (${esc((s.referenced_by || []).join(', '))})</div>`).join('')}</div>`
          : '';
        box.innerHTML = rmHtml + keepHtml;
      }
      const secChk = $('modelDeleteSecondChk');
      const secWrap = $('modelDeleteSecondWrap');
      if (secChk) secChk.checked = false;
      if (secWrap) secWrap.classList.toggle('is-hidden', mode !== 'clean_complete');
      openModal('modelDeleteModal');
    } catch (err) {
      flashStatus(String(err));
    }
  }

  async function openUninstallModal() {
    applyModalTranslations();
    try {
      const plan = await invoke('plan_exis_uninstall');
      const box = $('uninstallPlanBox');
      if (box) {
        const own = (plan.exis_owned_paths || []).map((p) => `<div><code class="path">${esc(p.path)}</code> (${p.exists ? fmtBytes(p.size_bytes) : esc(t('uninstall_missing'))})</div>`).join('');
        const prot = (plan.protected_user_ai_paths || []).map((p) => `<div class="muted">${esc(t('uninstall_preserved'))} <code class="path">${esc(p)}</code></div>`).join('');
        box.innerHTML = own + (prot ? `<div class="mt-8">${prot}</div>` : '');
      }
      openModal('uninstallModal');
    } catch (err) {
      flashStatus(String(err));
    }
  }

  async function handleAction(action, arg) {
    if (action === 'open-tab') {
      const normalized = arg === 'prefs' ? 'system' : arg;
      activeTab = TABS.includes(normalized) ? normalized : 'cockpit';
      if (activeTab === 'models' && !inventory) await refreshInventory();
      else if (activeTab === 'storage' && !storageOverview) await refreshStorage();
      else if (activeTab === 'system' && launchAgents === null) await refreshLaunchAgents();
      else await renderView(false);
    } else if (action === 'finish-onboarding') {
      showOnboarding = false;
      const normalized = arg === 'prefs' ? 'system' : arg;
      activeTab = TABS.includes(normalized) ? normalized : 'cockpit';
      if (cfg && !cfg.onboarding_seen) {
        cfg.onboarding_seen = true;
        await invoke('save_config', { newCfg: cfg }).catch(() => {});
      }
      if (activeTab === 'storage' && !storageOverview) await refreshStorage();
      else await renderView(true);
    } else if (action === 'show-onboarding') {
      showOnboarding = true;
      await renderView(false);
    } else if (action === 'refresh') {
      await renderView(true);
    } else if (action === 'refresh-models') {
      await refreshInventory();
    } else if (action === 'inspect-model') {
      selectedModelIdx = Number(arg);
      openAccordions.add('mod-paths');
      await renderView(false);
    } else if (action === 'open-backups') {
      activeTab = 'system';
      openAccordions.add('sys-backups');
      if (launchAgents === null) await refreshLaunchAgents();
      else await renderView(false);
    } else if (action === 'kv-calc-class') {
      kvCalcClass = arg || '8b';
      openAccordions.add('mod-calc');
      await renderView(false);
    } else if (action === 'kv-calc-prec') {
      kvCalcPrecision = arg || 'q8_0';
      openAccordions.add('mod-calc');
      await renderView(false);
    } else if (action === 'diagnose-model') {
      const m = inventory?.models?.[Number(arg)];
      if (!m) return;
      openAccordions.add('mod-calc');
      const meta = await invoke('inspect_model_metadata', { provider: m.provider, modelId: m.id }).catch(() => null);
      fitDiagnosis = await invoke('diagnose_model_fit', {
        input: {
          model_name: m.name,
          weights_bytes: m.total_size_bytes,
          num_layers: meta?.num_layers || 32,
          num_kv_heads: meta?.num_kv_heads || 8,
          head_dim: meta?.head_dim || 128,
          context_length: Math.min(meta?.context_length || 8192, 16384),
          kv_precision: 'q8_0',
          parallel_requests: 1,
          flash_attention: true,
          quantization: m.quantization || null
        }
      });
      await renderView(false);
    } else if (action === 'plan-safe-delete') {
      await openModelDeleteModal(arg, 'safe');
    } else if (action === 'plan-clean-delete') {
      await openModelDeleteModal(arg, 'clean_complete');
    } else if (action === 'confirm-model-delete') {
      if (!pendingDelete) return;
      const sec = Boolean($('modelDeleteSecondChk')?.checked);
      if (pendingDelete.mode === 'clean_complete' && !sec) {
        $('modelDeleteSecondChk')?.focus();
        return;
      }
      closeModals();
      await invoke('apply_model_delete', {
        provider: pendingDelete.provider,
        modelId: pendingDelete.modelId,
        mode: pendingDelete.mode,
        confirmed: true,
        secondConfirm: sec
      });
      pendingDelete = null;
      await refreshInventory();
    } else if (action === 'reveal-path') {
      await invoke('reveal_model_in_finder', { path: arg }).catch((e) => flashStatus(String(e)));
    } else if (action === 'scan-storage') {
      await refreshStorage();
    } else if (action === 'reveal-storage') {
      await invoke('reveal_storage_path', { path: arg }).catch((e) => flashStatus(String(e)));
    } else if (action === 'plan-trash-paths') {
      openStorageTrashModal(arg);
    } else if (action === 'confirm-storage-trash') {
      const targets = pendingTrashPaths.slice();
      pendingTrashPaths = [];
      closeModals();
      if (!targets.length) return;
      const res = await invoke('trash_storage_paths', { paths: targets, confirmed: true }).catch((e) => {
        flashStatus(String(e));
        return null;
      });
      if (res) {
        const msg = res.trashed_paths.length
          ? t('status_trashed', { count: res.trashed_paths.length, size: fmtBytes(res.reclaimed_bytes) })
          : (res.skipped_paths[0] || t('status_trash_none'));
        storageOverview = await invoke('scan_storage_overview').catch(() => storageOverview);
        if (selectedLeftoverApp) {
          appLeftoverPlan = await invoke('scan_app_leftovers', { appPath: selectedLeftoverApp }).catch(() => null);
        }
        flashStatus(msg);
      }
      await renderView(true);
    } else if (action === 'scan-app-leftovers') {
      const appPath = String($('appLeftoverSelect')?.value || '');
      if (!appPath) return;
      selectedLeftoverApp = appPath;
      openAccordions.add('st-apps');
      appLeftoverPlan = await invoke('scan_app_leftovers', { appPath }).catch((e) => {
        flashStatus(String(e));
        return null;
      });
      await renderView(false);
    } else if (action === 'refresh-launch-agents') {
      await refreshLaunchAgents();
    } else if (action === 'toggle-launch-agent') {
      const sep = arg.indexOf('|');
      if (sep < 0) return;
      const enable = arg.slice(0, sep) === 'enable';
      const plistPath = arg.slice(sep + 1);
      await invoke('toggle_launch_agent', { plistPath, enable, confirmed: true })
        .then((item) => flashStatus(t(enable ? 'status_agent_enabled' : 'status_agent_disabled', { label: item.label })))
        .catch((e) => flashStatus(String(e)));
      await refreshLaunchAgents();
    } else if (action === 'copy-text') {
      await invoke('copy_text', { text: arg });
      flashStatus(t('status_copied'));
    } else if (action === 'copy-report') {
      const pre = document.querySelector('.report-pre');
      if (pre) {
        await invoke('copy_text', { text: pre.textContent || '' });
        flashStatus(t('status_report_copied'));
      }
    } else if (action === 'unload-ollama') {
      const n = await invoke('unload_ollama');
      flashStatus(n > 0 ? t('status_unloaded', { count: n }) : t('status_no_loaded'));
      await renderView(true);
    } else if (action === 'open-clean-modal') {
      openCleanModal();
    } else if (action === 'confirm-clean') {
      const apps = Array.from(document.querySelectorAll('.clean-app-chk:checked')).map((el) => el.value);
      const unloadModels = Boolean($('cleanUnloadModels')?.checked);
      closeModals();
      if (!apps.length && !unloadModels) return;
      const res = await invoke('clean_memory', { apps, unloadModels });
      flashStatus(t('status_ram_freed', { size: fmtBytes(res.reclaimed_bytes) }));
      await renderView(true);
    } else if (action === 'quit-single-app') {
      await invoke('quit_single_app', { appName: arg });
      await renderView(true);
    } else if (action === 'restore-legacy-auto') {
      await invoke('restore_legacy_fan_auto')
        .then(() => flashStatus(t('status_fans_auto')))
        .catch((e) => flashStatus(String(e?.message || e)));
      await renderView(true);
    } else if (action === 'open-remove-helper-modal') {
      openRemoveHelperModal();
    } else if (action === 'confirm-remove-helper') {
      closeModals();
      await invoke('uninstall_fan_helper', { confirmed: true })
        .then(() => flashStatus(t('status_helper_removed')))
        .catch((e) => flashStatus(String(e?.message || e)));
      await renderView(true);
    } else if (action === 'preview-profile') {
      const idx = Number(arg);
      const profiles = await invoke('list_optimization_profiles');
      const p = profiles[idx];
      if (!p) return;
      selectedProfileIdx = idx;
      pendingProfileTuning = {
        flash_attention: p.flash_attention,
        kv_cache_type: p.kv_cache_type,
        keep_alive: p.keep_alive,
        max_loaded_models: String(p.max_loaded_models),
        num_parallel: String(p.num_parallel),
        has_plist_backup: false
      };
      pendingDiff = await invoke('preview_ollama_transaction', { tuning: pendingProfileTuning });
      await renderView(false);
    } else if (action === 'apply-pending-diff') {
      if (!pendingProfileTuning) return;
      flashStatus(t('status_applying_profile'));
      await invoke('apply_ollama_transaction', { tuning: pendingProfileTuning, restartOllama: true, confirmed: true })
        .then(() => {
          pendingDiff = null;
          pendingProfileTuning = null;
          selectedProfileIdx = null;
          flashStatus(t('status_profile_applied'));
        })
        .catch((e) => flashStatus(String(e)));
      await renderView(true);
    } else if (action === 'cancel-pending-diff') {
      pendingDiff = null;
      pendingProfileTuning = null;
      selectedProfileIdx = null;
      await renderView(false);
    } else if (action === 'preview-manual-tuning' || action === 'apply-manual-tuning') {
      openAccordions.add('ai-advanced');
      const manualTuning = {
        flash_attention: Boolean($('manualFlashAttn')?.checked),
        kv_cache_type: String($('manualKvCache')?.value || 'f16'),
        keep_alive: String($('manualKeepAlive')?.value || '5m'),
        max_loaded_models: String($('manualMaxModels')?.value || '1'),
        num_parallel: String($('manualNumParallel')?.value || '1'),
        has_plist_backup: false
      };
      selectedProfileIdx = null;
      if (action === 'preview-manual-tuning') {
        pendingProfileTuning = manualTuning;
        pendingDiff = await invoke('preview_ollama_transaction', { tuning: manualTuning });
        await renderView(false);
      } else {
        flashStatus(t('status_saving_manual'));
        await invoke('apply_ollama_transaction', { tuning: manualTuning, restartOllama: true, confirmed: true })
          .then(() => {
            pendingDiff = null;
            pendingProfileTuning = null;
            flashStatus(t('status_manual_applied'));
          })
          .catch((e) => flashStatus(String(e)));
        await renderView(true);
      }
    } else if (action === 'ctrl-ollama') {
      const actionKey = arg === 'start'
        ? 'status_ollama_start'
        : arg === 'restart'
          ? 'status_ollama_restart'
          : arg === 'stop'
            ? 'status_ollama_stop'
            : 'status_ollama_action';
      flashStatus(t(actionKey, { action: arg }));
      await invoke('control_ollama', { action: arg }).catch((e) => flashStatus(String(e)));
      await renderView(true);
    } else if (action === 'prune-tx-history') {
      const n = await invoke('prune_transaction_history').catch((e) => {
        flashStatus(String(e));
        return 0;
      });
      if (n > 0) flashStatus(t('status_archive_pruned', { count: n }));
      await renderView(true);
    } else if (action === 'run-benchmark') {
      const selectEl = $('benchModelSelect');
      const model = (selectEl && selectEl.value) || selectedBenchModel || lastSnap?.installed_models?.[0]?.name;
      if (!model) {
        flashStatus(t('status_bench_no_model'));
        return;
      }
      openAccordions.add('ai-bench');
      const promptEl = $('benchCustomPrompt');
      if (promptEl) customPrompt = promptEl.value;
      const promptToSend = customPrompt.trim() || 'Explain unified memory on Apple Silicon in three clear sentences.';
      selectedBenchModel = model;
      benchRunning = true;
      statusMessage = t('status_bench_running', { model });
      await renderView(false);
      const res = await invoke('run_model_benchmark', {
        req: {
          backend: 'ollama',
          base_url: 'http://127.0.0.1:11434',
          model,
          prompt: promptToSend,
          num_predict: 96,
          context_length: 4096,
          disable_thinking: false,
          kv_cache_type: null,
          flash_attention: null
        }
      }).catch((e) => {
        flashStatus(String(e));
        return null;
      });
      benchRunning = false;
      if (res) {
        if (!benchBefore) {
          benchBefore = res;
          flashStatus(t('status_bench_baseline'));
        } else {
          benchAfter = res;
          flashStatus(t('status_bench_compared'));
        }
      }
      await renderView(true);
    } else if (action === 'reset-benchmark') {
      benchBefore = null;
      benchAfter = null;
      flashStatus(t('status_bench_reset'));
      await renderView(false);
    } else if (action === 'undo-last-tx') {
      await invoke('undo_last_transaction', { restartOllama: true })
        .then(() => flashStatus(t('status_tx_undone')))
        .catch((e) => flashStatus(String(e)));
      await renderView(true);
    } else if (action === 'restore-tx-point') {
      await invoke('restore_transaction_point', { txId: arg, restartOllama: true })
        .then(() => flashStatus(t('status_tx_restored')))
        .catch((e) => flashStatus(String(e)));
      await renderView(true);
    } else if (action === 'restore-all-tx') {
      await invoke('restore_all_transactions', { restartOllama: true })
        .then(() => flashStatus(t('status_tx_restored_all')))
        .catch((e) => flashStatus(String(e)));
      await renderView(true);
    } else if (action === 'toggle-lang') {
      if (!cfg) return;
      cfg.lang = currentLang() === 'en' ? 'tr' : 'en';
      syncLocale();
      await invoke('save_config', { newCfg: cfg });
      await renderView(false);
    } else if (action === 'toggle-theme') {
      applyTheme(themeMode === 'system' ? 'dark' : (themeMode === 'dark' ? 'light' : 'system'));
      await renderView(false);
    } else if (action === 'open-uninstall-modal') {
      await openUninstallModal();
    } else if (action === 'confirm-uninstall') {
      const restoreSettings = Boolean($('uninstallRestoreTx')?.checked);
      const removeAppBundle = Boolean($('uninstallRemoveApp')?.checked);
      closeModals();
      await invoke('apply_exis_uninstall', {
        req: {
          confirmed: true,
          restore_exis_settings: restoreSettings,
          remove_app_bundle: removeAppBundle
        }
      })
        .then((r) => flashStatus(t('status_uninstalled', { count: (r.removed_paths || []).length })))
        .catch((e) => flashStatus(String(e)));
      await renderView(true);
    } else if (action === 'open-activity-monitor') {
      invoke('open_activity_monitor').catch(() => {});
    } else if (action === 'hide-window') {
      invoke('hide_window').catch(() => {});
    } else if (action === 'close-modals') {
      closeModals();
    }
  }

  document.addEventListener('click', (e) => {
    const btn = e.target.closest('[data-action]');
    if (!btn || btn.disabled) return;
    handleAction(btn.dataset.action, btn.dataset.arg || '').catch((err) => flashStatus(String(err)));
  });

  document.addEventListener('input', (e) => {
    if (e.target && e.target.id === 'benchCustomPrompt') {
      customPrompt = e.target.value;
    }
  });

  document.addEventListener('toggle', (e) => {
    const d = e.target;
    if (d && d.tagName === 'DETAILS' && d.dataset?.acc) {
      if (d.open) openAccordions.add(d.dataset.acc);
      else openAccordions.delete(d.dataset.acc);
    }
  }, true);

  document.addEventListener('change', async (e) => {
    if (e.target.id === 'appLeftoverSelect') {
      selectedLeftoverApp = e.target.value;
      return;
    }
    if (e.target.dataset?.select === 'bench-model') {
      selectedBenchModel = e.target.value;
      return;
    }
    const pref = e.target.dataset?.pref;
    if (!pref || !cfg) return;
    const checked = Boolean(e.target.checked);
    if (pref === 'launch_at_login') {
      await invoke('set_launch_at_login', { enable: checked });
    } else if (pref === 'temp_unit_f') {
      cfg.use_fahrenheit = checked;
      await invoke('save_config', { newCfg: cfg });
    } else if (pref in cfg) {
      cfg[pref] = checked;
      await invoke('save_config', { newCfg: cfg });
    }
    await renderView(true);
  });

  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') {
      if (closeModals()) e.preventDefault();
      return;
    }
    if (document.querySelector('.modal-backdrop.open')) return;
    if (isEditableElement(document.activeElement) || isEditableElement(e.target)) return;
    if (!e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;

    const key = e.key.toLowerCase();
    if (key === 'w') {
      e.preventDefault();
      invoke('hide_window').catch(() => {});
    } else if (key === 'r') {
      e.preventDefault();
      handleAction('refresh', '').catch((err) => flashStatus(String(err)));
    } else if (!showOnboarding && key === ',') {
      e.preventDefault();
      handleAction('open-tab', 'system').catch((err) => flashStatus(String(err)));
    } else if (!showOnboarding && key >= '1' && key <= '6') {
      e.preventDefault();
      handleAction('open-tab', TABS[Number(key) - 1]).catch((err) => flashStatus(String(err)));
    }
  });

  listen('open-tab', (e) => handleAction('open-tab', String(e.payload || 'cockpit')));
  listen('open-clean-modal', async () => {
    activeTab = 'cockpit';
    await renderView(true);
    openCleanModal();
  });

  (async function init() {
    applyTheme(themeMode);
    try {
      cfg = await invoke('get_config');
      syncLocale();
      showOnboarding = !cfg.onboarding_seen;
      await renderView(false, true);
      inventory = await invoke('get_unified_models').catch(() => null);
      await renderView(true, false);
      scheduleRefresh();
    } catch (err) {
      await renderView(false, false, String(err));
    }
  })();
})();
