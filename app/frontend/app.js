const { invoke } = window.__TAURI__.core;
    const { listen } = window.__TAURI__.event;

    let cfg = null;
    let appVersion = '2.5.0';
    let lastFocusedBeforeModal = null;
    let lastSnap = null;
    let lastTuning = null;
    let lastReport = '';
    const ramHistory = [];
    let timer = null;
    let activeTab = 'cockpit';

    const elCache = Object.create(null);
    const prevText = Object.create(null);
    const prevHtml = Object.create(null);
    let chartPoly = null;
    let chartLine = null;
    let lastChartPts = '';
    let prevSensorLayoutKey = '';
    let sensorValCells = [];
    let prevSensorVals = [];
    let prevSensorClasses = [];

    function $(id) {
      return elCache[id] || (elCache[id] = document.getElementById(id));
    }

    function setText(id, val) {
      const s = String(val);
      if (prevText[id] === s) return;
      prevText[id] = s;
      const el = $(id);
      if (el) el.textContent = s;
    }

    function setHtml(id, html) {
      if (prevHtml[id] === html) return;
      prevHtml[id] = html;
      const el = $(id);
      if (el) el.innerHTML = html;
    }

    function resetDomMemo() {
      for (const k in prevText) delete prevText[k];
      for (const k in prevHtml) delete prevHtml[k];
      prevSensorLayoutKey = '';
      sensorValCells = [];
      prevSensorVals = [];
      prevSensorClasses = [];
    }

    const SENSOR_ICONS = {
      wifi: '<svg class="u-s43 ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M5 12.5a10 10 0 0 1 14 0M8.5 16a5 5 0 0 1 7 0M12 19.5h.01"/></svg>',
      cpu:  '<svg class="u-s44 ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4"/></svg>',
      gpu:  '<svg class="u-s45 ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="3" y="6" width="18" height="12" rx="2"/><circle cx="9" cy="12" r="2.5"/><path d="M15 10h3M15 14h3"/></svg>',
      mem:  '<svg class="u-s46 ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="3" y="7" width="18" height="10" rx="2"/><path d="M7 11v2M11 11v2M15 11v2"/></svg>',
      power:'<svg class="u-s47 ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 2v10M18.4 6.6a9 9 0 1 1-12.8 0"/></svg>',
      ssd:  '<svg class="u-s48 ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="3" y="5" width="18" height="14" rx="2"/><path d="M7 15h10M7 10h2"/></svg>'
    };

    const I18N = {
      tr: {
        tCockpit: 'Kokpit', tFan: 'Fan Kontrolü', tModels: 'Modeller', tTuning: 'AI Ayarları', tDebug: 'Debug & Rapor', tPrefs: 'Tercihler',
        btnHide: 'Menü çubuğuna gizle', btnPrefs: 'Tercihler...', btnCustom: 'Özel...', btnUnload: 'AI Modelini Temizle', btnCleanMem: 'Belleği Temizle',
        ramTitle: 'Birleşik Bellek (RAM)', tempTitle: 'Çip Sıcaklığı', fanTitle: 'Fan & Soğutma',
        enginesTitle: 'Yerel AI Motorları & Bellek Yönetimi', topAppsTitle: 'En Çok RAM Kullanan Uygulamalar',
        sensorsTitle: 'Sıcaklık Sensörleri', colSensor: 'Sensör', colValue: 'Değer', readingSensors: 'Sensörler okunuyor...', noSensors: 'Sensör bulunamadı.',
        scanning: 'Taranıyor...', freeLbl: 'Boş', ssdFreeLbl: 'SSD Boş', sensorsUnit: 'sensör',
        sysHidden: 'Sistem gizli', sysAll: 'Tümü', btnQuit: 'Kapat',
        noEngines: 'Aktif yerel AI motoru algılanmadı (Ollama, LM Studio, MLX, llama.cpp, ComfyUI).',
        pressureNormal: 'Normal', pressureWarn: 'Uyarı', pressureCrit: 'Kritik', pressureUnknown: 'Bilinmiyor', msgSaveErr: 'Ayarlar kaydedilemedi',
        tempNa: 'Okunamadı', tempCool: 'Serin', tempNormal: 'Normal', tempWarm: 'Sıcak', tempHot: 'Soğut!',
        fitTitle: 'Genel Boyut Rehberi (Q4)', installedTitle: 'Kurulu Ollama Modelleri', btnRefresh: 'Yenile',
        catalogTitle: 'Popüler Yerel AI Modelleri (Bu Mac\'e Uygunluk)', availLbl: 'Kullanılabilir',
        fitOk: 'Rahat', fitSwap: 'Swap Riski', fitLow: 'Yetersiz', btnCmd: 'Komut',
        noInstalledModels: 'Kurulu Ollama modeli bulunamadı.',
        fitTooltip: 'Aktif yüklü model RAM\'i geri kazanılabilir sayılır. KV Cache çarpanı: {kv} (x{mult})',
        fanSafetyBannerHtml: '<strong>Güvenlik Kilidi Aktif:</strong> Çip sıcaklığı 88°C eşiğine ulaştığı için maksimum soğutma devrede.',
        fanReadOnlyTitle: 'Fan Kontrolü Salt-Okunur Modda',
        fanReadOnlyDesc: 'Devir ayarlamak için açık risk onayı ve tek seferlik yönetici izniyle yerel fan yardımcısı (4750 root:staff) kurulur; sonrasında şifre sormaz.',
        btnEnableFan: 'Etkinleştir...', btnUpdateHelper: 'Güncelle...', fanEditorTitle: 'Özel Fan Ayarı (Manuel)', badgeCustomActive: 'Özel Ayar Aktif', btnResetDefaults: 'Varsayılana Sıfırla', msgResetDefaults: 'Fan profilleri varsayılana sıfırlandı (Otomatik).', fanlessTitle: 'Fansız Mac Modeli (Pasif Soğutma)', fanlessDesc: 'Bu Mac modelinde donanım fanı bulunmuyor. Sıcaklık sensörleri ve bellek koruması canlı çalışmaya devam eder.', fanlessBadge: 'Pasif Soğutma', fanlessShort: 'Fansız',
        bannerSensorFault: 'Sensör okuma hatası: Güvenlik için fanlar macOS Otomatik moduna döndürüldü.',
        bannerHelperError: 'Fan yardımcısı hatası: Güvenlik için macOS Otomatik modu devrede.',
        legacyHelperWarnTitle: 'Eski Fan Yardımcısı Algılandı (Watchdog Güncellemesi Gerekli)',
        legacyHelperWarnDesc: 'Sisteminizde eski sürüm bir exis-fan-helper kurulu. Çökme koruması (watchdog) ve 4750 izin sıkılaştırması için yardımcıyı güncelleyin veya kaldırın.',
        fanRiskAckLbl: 'AppleSMC fan kontrolünün düşük seviyeli donanım kayıtlarına yazdığını ve sorumluluğun bana ait olduğunu onaylıyorum (TERMS.md).',
        fanModeAutoHtml: '<strong>Otomatik (macOS)</strong> — Sistem sıcaklığa göre yönetir',
        fanModeFixedHtml: '<strong>Sabit devir değeri</strong>',
        fanModeSensorHtml: '<strong>Sensör-bazlı değer</strong>',
        lblTrackSensor: 'Takip edilecek sensör:', lblStartTemp: 'Hızlanmaya başlama (°C):', lblMaxTemp: 'Maksimum hız sıcaklığı (°C):',
        btnApply: 'Uygula', btnSaveAsProfile: 'Profil Olarak Kaydet...',
        autoCoolTitle: 'Otomatik Geçiş & Termal Koruma', lblAutoRule: 'Otomatik Geçiş Kuralı', lblSingleChoice: 'Tek seçim', optAsOff: 'Kapalı', optAsAi: 'Yerel AI Yükü', optAsStress: 'Ağır Sistem Yükü', lblThermalGuard: 'Termal Koruma Modu', lblGuardFloor: 'Denge: 2000 RPM', lblGuardOffShort: 'Kapalı', lblCockpitAutoSwitch: 'Otomatik Geçiş', lblCockpitThermal: 'Termal Koruma', tgDescOff: 'Yumuşak kademeli koruma kapalı. Yalnızca zorunlu 100°C acil donanım sınırı arka planda kilitli kalır.', optTgSoft: 'Yumuşak (95°C)', optTgBalanced: 'Dengeli (90°C)', optTgLate: 'Geç (98°C)', tgDescSoft: '95°C aşılınca kademeli (+300 RPM) yükselir, 86°C\'de 2000 RPM dengesinde kalır. 100°C acil sınır kilitlidir.', tgDescBalanced: '90°C aşılınca kademeli (+300 RPM) yükselir, 82°C\'de 2000 RPM dengesinde kalır. 100°C acil sınır kilitlidir.', tgDescLate: '98°C aşılınca kademeli (+300 RPM) yükselir, 88°C\'de 2000 RPM dengesinde kalır. 100°C acil sınır kilitlidir.', bannerRampingHtml: '<strong>Yumuşak Termal Koruma:</strong> Ortalama çip sıcaklığı eşiği aştığı için fan devri kademeli artırılıyor.', bannerHoldingHtml: '<strong>Termal Denge Aktif (2000 RPM):</strong> Çip hedef sıcaklığa indirildi; yük bitene kadar 2000 RPM tabanında tutuluyor.', bannerEmergencyHtml: '<strong>Acil Termal Koruma (100°C):</strong> Maksimum soğutma devrede; çip 95°C altına inince yumuşak kademeye geçer.',
        autoCoolAiTitle: 'Yerel AI yükü algılandığında soğutmayı aç',
        autoCoolAiDesc: 'Ollama, LM Studio, llama.cpp, Apple MLX veya ComfyUI aktif yük çalıştırdığında seçili profile geçer.',
        autoCoolStressTitle: 'Yüksek sistem stresi / yük altında soğutmayı aç',
        autoCoolStressDesc: 'CPU yükü %75\'i veya çip sıcaklığı 70°C\'yi geçtiğinde (render, derleme, oyun, AI) seçili profile geçer.',
        autoCoolProfileLbl: 'Tetiklendiğinde kullanılacak profil:',
        boostActive: 'Otomatik Soğutma Devrede', boostReady: 'Hazır · Beklemede', boostOff: 'Pasif',
        fanProfilesTitle: 'Fan Profilleri', btnCreateProfile: '+ Profil Oluştur', btnDelete: 'Sil', badgeActive: 'Aktif',
        presetAutoDesc: 'macOS otomatik eğrisi', presetFixedDesc: 'Sabit {rpm} RPM',
        hwSafetyTitle: 'Donanım Güvenliği', btnRemoveHelper: 'Yardımcıyı Kaldır',
        hwSafetyHtml: '• Donanım minimum devrinin altına inilemez.<br/>• Seçili eşikte kademeli artış ve <strong>2000 RPM</strong> denge tabanı; <strong>100°C</strong> acil sınır kilitlidir.<br/>• Uygulama kapatılırken fan otomatik olarak <strong>macOS Otomatik</strong> moduna iade edilir.<br/>• <strong>Risk Bilgilendirmesi:</strong> AppleSMC fan yazma işlemi belgelenmemiş düşük seviyeli donanım kayıtlarını kullanır; etkinleştirildiğinde kullanım sorumluluğu kullanıcıya aittir (bkz. TERMS.md).',
        tuningTitle: 'Ollama Bellek & Hız Optimizasyonu',
        lblFlashAttn: 'Flash Attention', descFlashAttn: 'Uzun bağlamda daha hızlı yanıt ve daha düşük VRAM',
        lblKvCache: 'KV Cache Tipi', descKvCache: 'q8_0 kalite kaybı olmadan yaklaşık %35 RAM tasarrufu sağlar',
        optKvF16: 'f16 (Varsayılan)', optKvQ8: 'q8_0 (Önerilen · 16 GB Mac)', optKvQ4: 'q4_0 (Maksimum Tasarruf)',
        lblKeepAlive: 'Model Bellekte Kalma (Keep-Alive)', descKeepAlive: 'İş bittikten sonra model RAM\'de ne kadar tutulsun',
        optKa0: '0 (Hemen İndir)', optKa5: '5 dakika', optKa15: '15 dakika', optKa30: '30 dakika',
        lblMaxModels: 'Aynı Anda Yüklü Maks. Model', descMaxModels: '16 GB Mac için 1 önerilir',
        optM1: '1 model', optM2: '2 model', optM3: '3 model',
        lblNumParallel: 'Paralel İstek Sayısı', descNumParallel: 'Tek kullanıcı için 1 en düşük bellek kullanımını verir',
        btnSaveRestart: 'Kaydet ve Ollama\'yı Yeniden Başlat', btnSaveOnly: 'Sadece Kaydet', btnRestorePlist: 'Geri Al',
        serviceCtrlTitle: 'Ollama Servis Kontrolü', btnStart: 'Başlat', btnRestart: 'Yeniden Başlat', btnStop: 'Durdur',
        envVerifyTitle: 'Aktif Ortam Değişkenleri (Canlı Doğrulama)',
        msgSavedRestarted: 'Kaydedildi ve Ollama yeniden başlatıldı.', msgSavedOnly: 'Ortam değişkenleri kaydedildi.',
        msgRestoredPlist: 'Ollama plist yedeği geri yüklendi ve servis yeniden başlatıldı.',
        portScannerTitle: 'Canlı Yerel AI Port & Gecikme Tarayıcı', btnScan: 'Tara',
        portOpen: 'Açık · {ms}ms', portClosed: 'Kapalı',
        sysToolsTitle: 'Sistem Araçları', btnActivityMonitor: 'Etkinlik Monitörünü Aç', btnCopyReport: 'Ayrıntılı Raporu Kopyala',
        diagReportTitle: 'Ayrıntılı Sistem & Yerel AI Durum Raporu',
        healthOk: 'Sağlıklı', healthWarn: 'Dikkat', healthCrit: 'Kritik',
        msgCopiedReport: 'Ayrıntılı durum raporu panoya kopyalandı.',
        subGeneral: 'Genel', subSensors: 'T° Sensörler', subMenuBar: 'Menü Çubuğu Gösterimi',
        prefAutoStart: 'Sistemle birlikte otomatik olarak başlat', prefDock: 'Dock\'ta uygulama simgesini göster',
        prefHideSys: 'macOS sistem süreçlerini listeden gizle', prefTheme: 'Görünüm (Tema)',
        optThemeSystem: 'Sistem (macOS Açık / Koyu)', optThemeDark: 'Koyu (Graphite)', optThemeLight: 'Açık (Light)',
        prefRefresh: 'Yenileme sıklığı', optRef2: '2 saniye (Canlı)', optRef3: '3 saniye (Dengeli)', optRef5: '5 saniye', optRef10: '10 saniye (Pil Dostu)',
        prefSwap: 'Swap uyarı eşiği', optOff: 'Kapalı', prefLang: 'Dil / Language',
        prefShortcutsHtml: 'Klavye kısayolları: <strong>⌘1–6</strong> Sekmeler · <strong>⌘R</strong> Yenile · <strong>⌘,</strong> Tercihler · <strong>⌘W</strong> Menü çubuğuna gizle',
        prefFahr: 'Fahrenheit (°F) sıcaklık ölçeğini kullan', prefPrecise: 'Hassas ondalık değer göster (örn. 45.4°C)',
        prefSensorNote: 'Sıcaklık sensörleri doğrudan AppleSMC donanım kayıtlarından ve IOKit üzerinden salt-okunur okunur.',
        prefBarRam: 'Üst çubukta RAM yüzdesini göster (örn. 54%)', prefBarTemp: 'Üst çubukta CPU sıcaklığını göster (örn. 46°C)',
        prefBarFan: 'Üst çubukta Fan devrini göster (örn. 1000rpm)', prefBarAi: 'Üst çubukta aktif AI model sayısını göster (örn. 1 AI)',
        prefBarNoteHtml: 'Üst çubuk simgesine <strong>sol tıklayarak</strong> pencereyi açıp gizleyebilir, <strong>sağ tıklayarak</strong> fan profillerine, bellek temizliğine ve Çıkış seçeneğine ulaşabilirsin.',
        liveLbl: 'Canlı izleme',
        cleanModalTitle: 'Belleği Temizle',
        cleanModalDesc: 'Kapatmak istediğin arka plan uygulamalarını seç. Uygulamalar verilerini koruyacak şekilde normal kapatma (Quit) sinyaliyle kapatılır.',
        cleanUnloadChk: 'Aktif yerel AI modellerini de bellekten temizle',
        cleanNone: 'Kapatılacak arka plan uygulaması algılanmadı.',
        cleanRunning: 'Seçilen uygulamalar kapatılıyor ve bellek temizleniyor...',
        cleanClosedApps: '{n} uygulama kapatıldı ({list})', cleanUnloaded: '{n} AI modeli indirildi',
        cleanReclaimed: '+{size} RAM açıldı', cleanNothingLeft: 'Kapatılacak uygulama kalmadı.',
        btnCancel: 'İptal', btnConfirmClean: 'Seçilenleri Kapat ve Temizle',
        fanPermTitle: 'Fan Kontrolü Yetki Bilgilendirmesi',
        fanPermDesc: 'macOS güvenliği gereği fan hızını değiştirmek için yalnızca tek seferlik yönetici izniyle küçük, açık kaynak bir yardımcı kurulur:',
        fanPermDetailsHtml: '<div><strong>Kurulum Yolu:</strong> <code class="path">/Library/Application Support/EXIS/exis-fan-helper</code></div><div><strong>Kapsam:</strong> Sadece <code>auto</code>, <code>auto-all</code>, <code>set &lt;fan&gt; &lt;rpm&gt;</code> ve <code>watch</code> komutlarını kabul eder; ağ erişimi yoktur.</div><div><strong>Koruma:</strong> Klasör <code>root:wheel (755)</code>, dosya <code>root:staff (4750)</code> ile kilitlenir; kademeli termal koruma, 100°C acil sınır, çökme watchdog\'u ve çıkışta Otomatik moda dönüş zorunludur.</div><div><strong>Geri Alma:</strong> İstediğin zaman <em>Fan Kontrolü → Yardımcıyı Kaldır</em> ile tamamen silebilirsin.</div>',
        btnDismiss: 'Vazgeç', btnAllowHelper: 'Anladım, İzin Ver',
        msgWaitAdmin: 'macOS yönetici izni bekleniyor...', msgHelperReady: 'Fan kontrolü etkinleştirildi. Artık şifresiz yönetebilirsiniz.',
        msgHelperErr: 'İptal edildi veya hata oluştu: {err}',
        presetModalTitle: 'Yeni Fan Profili Oluştur',
        presetModalDesc: 'Soldaki güncel fan ayarını istediğin zaman tek tıkla kullanabileceğin bir profil olarak kaydet.',
        lblProfileName: 'Profil Adı', phProfileName: 'Örn. Gece AI, Ağır Render, Sessiz Çalışma',
        btnCreateActivate: 'Oluştur ve Etkinleştir',
        errProfileName: 'Lütfen profil için bir ad yazın.',
        sumAuto: 'Mod: Otomatik (macOS)', sumFixed: 'Mod: Sabit Devir · {rpm} RPM', sumSensor: 'Mod: Sensör-Bazlı · {sensor} ({s}°C → {m}°C)',
        msgAutoApplied: 'Otomatik (macOS) modu uygulandı.', msgCustomApplied: 'Yeni fan ayarı uygulandı.',
        msgCustomNeedHelper: 'Kaydedildi. Uygulamak için üstten "Etkinleştir..." butonuna tıklayın.',
        msgProfileDeleted: '"{name}" profili silindi.', msgProfileCreated: '"{name}" profili oluşturuldu ve etkinleştirildi.',
        customFixedName: 'Özel Sabit ({rpm} RPM)', customSensorName: 'Özel Sensör ({s}-{m}°C)',
        repTitle: '=== EXIS v{ver} DURUM RAPORU ===',
        prefVersionNote: 'EXIS v{ver} · Sıfır telemetri (PRIVACY.md) · İmzalı otomatik güncelleyici Developer ID + Ed25519 anahtarıyla etkinleştirilecektir. Temiz kaldırma: ./scripts/uninstall-exis.sh',
        repHw: 'Donanım     ', repRam: 'RAM         ', repSwapGpu: 'Swap & GPU  ', repStorage: 'Depolama    ',
        repTemp: 'Sıcaklık    ', repCool: 'Soğutma     ', repEngines: 'AI Motorlar ', repLoaded: 'Aktif Model ',
        repInstalled: 'Kurulu Adet ', repPorts: 'Açık Portlar', repTuning: 'Ollama Ayar ', repTop: 'Ağır Uyg.   ', repAdvice: 'Değerlendirme',
        repNone: 'Yok', repNoEngines: 'Aktif motor yok', repNoModels: 'Yüklü model yok', repFanless: 'Fansız tasarım',
        repInstalledCnt: '{n} Ollama modeli', repSensorCnt: 'Sensör', repProfile: 'Profil', repPressure: 'Baskı',
        repAdviceOk: 'Sistem yerel AI çalıştırmak için uygun.',
        repAdviceRam: 'Yüksek bellek baskısı! Belleği Temizle ile arka plan uygulamalarını kapat.',
        repAdviceTemp: 'Çip sıcaklığı yüksek! AI Soğutma profilini aç.'
      },
      en: {
        tCockpit: 'Cockpit', tFan: 'Fan Control', tModels: 'Models', tTuning: 'AI Tuning', tDebug: 'Debug & Report', tPrefs: 'Preferences',
        btnHide: 'Hide to Menu Bar', btnPrefs: 'Preferences...', btnCustom: 'Custom...', btnUnload: 'Unload AI Model', btnCleanMem: 'Clean Memory',
        ramTitle: 'Unified Memory (RAM)', tempTitle: 'Chip Temperature', fanTitle: 'Fan & Cooling',
        enginesTitle: 'Local AI Engines & Memory', topAppsTitle: 'Top RAM Consumers',
        sensorsTitle: 'Temperature Sensors', colSensor: 'Sensor', colValue: 'Value', readingSensors: 'Reading sensors...', noSensors: 'No sensors detected.',
        scanning: 'Scanning...', freeLbl: 'Free', ssdFreeLbl: 'SSD Free', sensorsUnit: 'sensors',
        sysHidden: 'System hidden', sysAll: 'All', btnQuit: 'Quit',
        noEngines: 'No active local AI engine detected (Ollama, LM Studio, MLX, llama.cpp, ComfyUI).',
        pressureNormal: 'Normal', pressureWarn: 'Warning', pressureCrit: 'Critical', pressureUnknown: 'Unknown', msgSaveErr: 'Failed to save settings',
        tempNa: 'N/A', tempCool: 'Cool', tempNormal: 'Normal', tempWarm: 'Warm', tempHot: 'Cool Down!',
        fitTitle: 'Universal Size Guide (Q4)', installedTitle: 'Installed Ollama Models', btnRefresh: 'Refresh',
        catalogTitle: 'Popular Local AI Models (Fit for This Mac)', availLbl: 'Available',
        fitOk: 'Fits', fitSwap: 'Swap Risk', fitLow: 'Low RAM', btnCmd: 'Copy Cmd',
        noInstalledModels: 'No installed Ollama models found.',
        fitTooltip: 'Loaded model RAM is counted as reclaimable. KV Cache factor: {kv} (x{mult})',
        fanSafetyBannerHtml: '<strong>Safety Override Active:</strong> Chip reached 88°C threshold; emergency max cooling is engaged.',
        fanReadOnlyTitle: 'Fan Control in Read-Only Mode',
        fanReadOnlyDesc: 'To adjust RPM, a minimal local fan helper (4750 root:staff) is installed once after explicit risk consent and admin authorization; no password needed afterward.',
        btnEnableFan: 'Enable...', btnUpdateHelper: 'Update...', fanEditorTitle: 'Custom Fan Control (Manual)', badgeCustomActive: 'Custom Active', btnResetDefaults: 'Reset Defaults', msgResetDefaults: 'Fan profiles restored to defaults (Automatic).', fanlessTitle: 'Fanless Mac Detected (Passive Cooling)', fanlessDesc: 'This Mac does not have a hardware fan. Temperature sensors and memory protection remain active.', fanlessBadge: 'Passive Cooling', fanlessShort: 'Fanless',
        bannerSensorFault: 'Sensor read fault: Fans restored to macOS Automatic mode for hardware safety.',
        bannerHelperError: 'Fan helper error: Fans kept in macOS Automatic mode for safety.',
        legacyHelperWarnTitle: 'Outdated Fan Helper Detected (Watchdog Update Recommended)',
        legacyHelperWarnDesc: 'An older exis-fan-helper binary is installed on this Mac. Update it for crash-safe watchdog support and 4750 permission hardening, or remove it cleanly.',
        fanRiskAckLbl: 'I acknowledge that AppleSMC fan control writes to undocumented hardware registers and I use it at my own risk (TERMS.md).',
        fanModeAutoHtml: '<strong>Automatic (macOS)</strong> — Managed dynamically by macOS',
        fanModeFixedHtml: '<strong>Fixed RPM value</strong>',
        fanModeSensorHtml: '<strong>Sensor-based curve</strong>',
        lblTrackSensor: 'Sensor to track:', lblStartTemp: 'Ramp start temp (°C):', lblMaxTemp: 'Max speed temp (°C):',
        btnApply: 'Apply', btnSaveAsProfile: 'Save as Profile...',
        autoCoolTitle: 'Auto-Switch & Thermal Guard', lblAutoRule: 'Auto-Switch Rule', lblSingleChoice: 'Single choice', optAsOff: 'Off', optAsAi: 'Local AI Load', optAsStress: 'Heavy Load', lblThermalGuard: 'Thermal Guard Mode', lblGuardFloor: 'Floor: 2000 RPM', lblGuardOffShort: 'Off', lblCockpitAutoSwitch: 'Auto-Switch', lblCockpitThermal: 'Thermal Guard', tgDescOff: 'Soft thermal ramp is off. Only the mandatory 100°C emergency hardware lock remains active.', optTgSoft: 'Soft (95°C)', optTgBalanced: 'Balanced (90°C)', optTgLate: 'Late (98°C)', tgDescSoft: 'Ramps gently (+300 RPM) at 95°C, settles to 2000 RPM at 86°C. 100°C hard emergency is always locked.', tgDescBalanced: 'Ramps gently (+300 RPM) at 90°C, settles to 2000 RPM at 82°C. 100°C hard emergency is always locked.', tgDescLate: 'Ramps gently (+300 RPM) at 98°C, settles to 2000 RPM at 88°C. 100°C hard emergency is always locked.', bannerRampingHtml: '<strong>Soft Thermal Guard:</strong> Average chip temperature exceeded threshold; ramping fan speed gradually.', bannerHoldingHtml: '<strong>Thermal Equilibrium (2000 RPM):</strong> Chip cooled to target; holding 2000 RPM floor until load ends.', bannerEmergencyHtml: '<strong>Emergency Thermal Lock (100°C):</strong> Max cooling engaged; returns to soft control below 95°C.',
        autoCoolAiTitle: 'Enable cooling on local AI workload',
        autoCoolAiDesc: 'Switches to the selected profile when Ollama, LM Studio, llama.cpp, Apple MLX, or ComfyUI runs an active workload.',
        autoCoolStressTitle: 'Enable cooling under heavy system load',
        autoCoolStressDesc: 'Switches to the selected profile when CPU exceeds 75% or chip temperature exceeds 70°C (rendering, builds, gaming, AI).',
        autoCoolProfileLbl: 'Profile to activate on trigger:',
        boostActive: 'Auto Cooling Active', boostReady: 'Armed · Standby', boostOff: 'Inactive',
        fanProfilesTitle: 'Fan Profiles', btnCreateProfile: '+ New Profile', btnDelete: 'Delete', badgeActive: 'Active',
        presetAutoDesc: 'macOS automatic curve', presetFixedDesc: 'Fixed {rpm} RPM',
        hwSafetyTitle: 'Hardware Safety', btnRemoveHelper: 'Remove Helper',
        hwSafetyHtml: '• Cannot drop below hardware minimum RPM.<br/>• Gradual thermal ramp with a <strong>2000 RPM</strong> equilibrium floor; <strong>100°C</strong> hard emergency lock.<br/>• Fan control automatically restores to <strong>macOS Automatic</strong> on app exit.<br/>• <strong>Risk Acknowledgment:</strong> AppleSMC fan writes rely on undocumented low-level hardware registers and are used strictly at your own risk when enabled (see TERMS.md).',
        tuningTitle: 'Ollama Memory & Speed Tuning',
        lblFlashAttn: 'Flash Attention', descFlashAttn: 'Faster long-context inference with lower VRAM overhead',
        lblKvCache: 'KV Cache Type', descKvCache: 'q8_0 saves ~35% KV cache memory with negligible quality loss',
        optKvF16: 'f16 (Default)', optKvQ8: 'q8_0 (Recommended · 16 GB Mac)', optKvQ4: 'q4_0 (Maximum Savings)',
        lblKeepAlive: 'Model Keep-Alive', descKeepAlive: 'How long models remain loaded in RAM after a request',
        optKa0: '0 (Unload Immediately)', optKa5: '5 minutes', optKa15: '15 minutes', optKa30: '30 minutes',
        lblMaxModels: 'Max Loaded Models', descMaxModels: '1 is recommended for 16 GB Apple Silicon Macs',
        optM1: '1 model', optM2: '2 models', optM3: '3 models',
        lblNumParallel: 'Parallel Requests', descNumParallel: '1 gives the lowest memory footprint for single-user setups',
        btnSaveRestart: 'Save & Restart Ollama', btnSaveOnly: 'Save Only', btnRestorePlist: 'Restore Backup',
        serviceCtrlTitle: 'Ollama Service Control', btnStart: 'Start', btnRestart: 'Restart', btnStop: 'Stop',
        envVerifyTitle: 'Active Environment Variables (Live Check)',
        msgSavedRestarted: 'Saved and restarted Ollama.', msgSavedOnly: 'Environment variables saved.',
        msgRestoredPlist: 'Restored Ollama plist from backup and restarted service.',
        portScannerTitle: 'Live Local AI Port & Latency Scanner', btnScan: 'Scan',
        portOpen: 'Open · {ms}ms', portClosed: 'Closed',
        sysToolsTitle: 'System Utilities', btnActivityMonitor: 'Open Activity Monitor', btnCopyReport: 'Copy Full Report',
        diagReportTitle: 'Detailed System & Local AI Diagnostic Report',
        healthOk: 'Healthy', healthWarn: 'Caution', healthCrit: 'Critical',
        msgCopiedReport: 'Diagnostic report copied to clipboard.',
        subGeneral: 'General', subSensors: 'T° Sensors', subMenuBar: 'Menu Bar Display',
        prefAutoStart: 'Launch automatically at login', prefDock: 'Show app icon in Dock',
        prefHideSys: 'Hide macOS system processes from list', prefTheme: 'Appearance (Theme)',
        optThemeSystem: 'System (macOS Light / Dark)', optThemeDark: 'Dark (Graphite)', optThemeLight: 'Light',
        prefRefresh: 'Refresh interval', optRef2: '2 seconds (Live)', optRef3: '3 seconds (Balanced)', optRef5: '5 seconds', optRef10: '10 seconds (Eco)',
        prefSwap: 'Swap warning threshold', optOff: 'Off', prefLang: 'Language / Dil',
        prefShortcutsHtml: 'Keyboard shortcuts: <strong>⌘1–6</strong> Tabs · <strong>⌘R</strong> Refresh · <strong>⌘,</strong> Preferences · <strong>⌘W</strong> Hide to menu bar',
        prefFahr: 'Use Fahrenheit (°F) temperature scale', prefPrecise: 'Show decimal precision (e.g. 45.4°C)',
        prefSensorNote: 'Temperature sensors are read directly from AppleSMC hardware registers and IOKit in read-only mode.',
        prefBarRam: 'Show RAM percentage in menu bar (e.g. 54%)', prefBarTemp: 'Show CPU temperature in menu bar (e.g. 46°C)',
        prefBarFan: 'Show Fan speed in menu bar (e.g. 1000rpm)', prefBarAi: 'Show active AI engine count in menu bar (e.g. 1 AI)',
        prefBarNoteHtml: '<strong>Left-click</strong> the menu bar item to toggle this window; <strong>right-click</strong> for fan profiles, memory cleanup, and Quit.',
        liveLbl: 'Live',
        cleanModalTitle: 'Clean Memory',
        cleanModalDesc: 'Select background apps to close. Apps receive a standard macOS Quit signal so unsaved work is respected.',
        cleanUnloadChk: 'Also unload active local AI models from RAM',
        cleanNone: 'No quittable background apps detected.',
        cleanRunning: 'Closing selected apps and freeing memory...',
        cleanClosedApps: 'Closed {n} app(s) ({list})', cleanUnloaded: 'Unloaded {n} AI model(s)',
        cleanReclaimed: '+{size} RAM freed', cleanNothingLeft: 'No apps left to close.',
        btnCancel: 'Cancel', btnConfirmClean: 'Quit Selected & Clean',
        fanPermTitle: 'Fan Control Permission Notice',
        fanPermDesc: 'Due to macOS security, modifying fan speed requires installing a minimal open-source helper once with administrator privileges:',
        fanPermDetailsHtml: '<div><strong>Install Path:</strong> <code class="path">/Library/Application Support/EXIS/exis-fan-helper</code></div><div><strong>Scope:</strong> Accepts only <code>auto</code>, <code>auto-all</code>, <code>set &lt;fan&gt; &lt;rpm&gt;</code>, and <code>watch</code>; zero network access.</div><div><strong>Protection:</strong> Locked to <code>root:wheel (755)</code> dir and <code>root:staff (4750)</code> binary; enforces soft thermal protection, 100°C emergency lock, crash-safe watchdog, and auto-restore on exit.</div><div><strong>Removal:</strong> Uninstall anytime via <em>Fan Control → Remove Helper</em>.</div>',
        btnDismiss: 'Cancel', btnAllowHelper: 'Understood, Authorize',
        msgWaitAdmin: 'Waiting for macOS administrator authorization...', msgHelperReady: 'Fan control enabled. No password required going forward.',
        msgHelperErr: 'Cancelled or error: {err}',
        presetModalTitle: 'Create New Fan Profile',
        presetModalDesc: 'Save the current fan settings on the left as a reusable one-click profile.',
        lblProfileName: 'Profile Name', phProfileName: 'e.g. Night AI, Heavy Render, Quiet Work',
        btnCreateActivate: 'Create & Activate',
        errProfileName: 'Please enter a profile name.',
        sumAuto: 'Mode: Automatic (macOS)', sumFixed: 'Mode: Fixed RPM · {rpm} RPM', sumSensor: 'Mode: Sensor-Based · {sensor} ({s}°C → {m}°C)',
        msgAutoApplied: 'Automatic (macOS) mode applied.', msgCustomApplied: 'Custom fan setting applied.',
        msgCustomNeedHelper: 'Saved. Click "Enable..." above to apply hardware fan speed.',
        msgProfileDeleted: 'Deleted profile "{name}".', msgProfileCreated: 'Created and activated "{name}".',
        customFixedName: 'Custom Fixed ({rpm} RPM)', customSensorName: 'Custom Sensor ({s}-{m}°C)',
        repTitle: '=== EXIS v{ver} STATUS REPORT ===',
        prefVersionNote: 'EXIS v{ver} · Zero telemetry (PRIVACY.md) · Signed auto-updater will ship with Developer ID + Ed25519 signing. Clean uninstall: ./scripts/uninstall-exis.sh',
        repHw: 'Hardware    ', repRam: 'RAM         ', repSwapGpu: 'Swap & GPU  ', repStorage: 'Storage     ',
        repTemp: 'Temperature ', repCool: 'Cooling     ', repEngines: 'AI Engines  ', repLoaded: 'Loaded Model',
        repInstalled: 'Installed   ', repPorts: 'Open Ports  ', repTuning: 'Ollama Env  ', repTop: 'Top Apps    ', repAdvice: 'Assessment  ',
        repNone: 'None', repNoEngines: 'No active engines', repNoModels: 'No models loaded', repFanless: 'Fanless design',
        repInstalledCnt: '{n} Ollama model(s)', repSensorCnt: 'Sensors', repProfile: 'Profile', repPressure: 'Pressure',
        repAdviceOk: 'System is ready for local AI workloads.',
        repAdviceRam: 'High memory pressure! Use Clean Memory to close background apps.',
        repAdviceTemp: 'High chip temperature! Enable an active cooling profile.'
      }
    };

    const BUILTIN_PRESET_NAMES = {
      tr: {
        auto: 'Otomatik (macOS)',
        quiet: 'Sessiz (1500 RPM)',
        ai_cool: 'Dengeli Eğri (52-78°C)',
        max: 'Tam Patlama (Maksimum)'
      },
      en: {
        auto: 'Automatic (macOS)',
        quiet: 'Quiet (1500 RPM)',
        ai_cool: 'Balanced Curve (52-78°C)',
        max: 'Full Blast (Max)'
      }
    };

    const SENSOR_CAT_EN = {
      'Sistem': 'System',
      'Bellek': 'Memory',
      'Güç': 'Power',
      'Depolama': 'Storage',
      'Disk Sürücüleri': 'Disk Drives'
    };

    function langKey() {
      return cfg && cfg.lang === 'en' ? 'en' : 'tr';
    }

    function t(key, vars) {
      const l = langKey();
      let str = (I18N[l] && I18N[l][key] !== undefined) ? I18N[l][key] : (I18N.tr[key] || key);
      if (vars) {
        for (const [k, v] of Object.entries(vars)) {
          str = str.replace(new RegExp('\\{' + k + '\\}', 'g'), String(v));
        }
      }
      return str;
    }

    function displayPresetName(p) {
      if (!p) return t('repNone');
      const map = BUILTIN_PRESET_NAMES[langKey()];
      if (p.builtin && map && map[p.id]) {
        return map[p.id];
      }
      return p.name;
    }

    function displayCategory(cat) {
      return langKey() === 'en' ? (SENSOR_CAT_EN[cat] || cat) : cat;
    }

    function pressureLevel(raw) {
      const s = String(raw || '').toLowerCase();
      if (s.includes('krit') || s.includes('crit')) return 'crit';
      if (s.includes('uyar') || s.includes('warn')) return 'warn';
      if (s.includes('norm')) return 'norm';
      return 'unknown';
    }

    function pressureText(raw) {
      const lv = pressureLevel(raw);
      if (lv === 'crit') return t('pressureCrit');
      if (lv === 'warn') return t('pressureWarn');
      if (lv === 'norm') return t('pressureNormal');
      return t('pressureUnknown');
    }

    function esc(s) {
      return String(s).replace(/[&<>"']/g, m => ({ '&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;' }[m]));
    }

    function applyTheme(mode) {
      const root = document.documentElement;
      if (mode === 'dark' || mode === 'light') root.setAttribute('data-theme', mode);
      else root.removeAttribute('data-theme');
    }

    function changeTheme(mode) {
      localStorage.setItem('exis_theme', mode);
      applyTheme(mode);
    }

    function applyLang() {
      if (!cfg) return;
      document.documentElement.lang = langKey();
      document.querySelectorAll('[data-i18n]').forEach(el => {
        const k = el.getAttribute('data-i18n');
        el.textContent = t(k);
      });
      document.querySelectorAll('[data-i18n-html]').forEach(el => {
        const k = el.getAttribute('data-i18n-html');
        el.innerHTML = t(k);
      });
      document.querySelectorAll('[data-i18n-placeholder]').forEach(el => {
        const k = el.getAttribute('data-i18n-placeholder');
        el.setAttribute('placeholder', t(k));
      });
      resetDomMemo();
      renderPresetsUI();
      setText('prefVersionInfo', t('prefVersionNote', { ver: appVersion }));
      if (lastSnap) renderSnapshot(lastSnap);
    }

    function openTab(name) {
      if (activeTab === name) return;
      activeTab = name;
      document.querySelectorAll('.pane').forEach(p => p.classList.remove('active'));
      document.querySelectorAll('.nav-btn').forEach(b => {
        b.classList.remove('active');
        b.setAttribute('aria-selected', 'false');
      });
      const pane = $('pane-' + name);
      if (pane) pane.classList.add('active');
      const btn = document.querySelector(`.nav-btn[data-tab="${name}"]`);
      if (btn) {
        btn.classList.add('active');
        btn.setAttribute('aria-selected', 'true');
      }
      if (lastSnap) renderActiveTab(lastSnap);
    }

    function openPrefTab(name, el) {
      document.querySelectorAll('.subpane').forEach(p => p.classList.remove('active'));
      document.querySelectorAll('.subtab').forEach(b => b.classList.remove('active'));
      document.getElementById('pref-' + name).classList.add('active');
      el.classList.add('active');
    }

    function closeModals() {
      document.querySelectorAll('.modal-backdrop').forEach(m => m.classList.remove('open'));
      if (lastFocusedBeforeModal && typeof lastFocusedBeforeModal.focus === 'function') {
        lastFocusedBeforeModal.focus();
      }
      lastFocusedBeforeModal = null;
    }

    function fmtBytes(bytes) {
      const gb = bytes / (1024 ** 3);
      return gb >= 1 ? gb.toFixed(1) + ' GB' : Math.round(bytes / (1024 ** 2)) + ' MB';
    }

    function fmtTemp(c) {
      if (c === null || c === undefined || !cfg) return '--';
      const val = cfg.use_fahrenheit ? (c * 9 / 5 + 32) : c;
      const unit = cfg.use_fahrenheit ? '°F' : '°C';
      return (cfg.precise_temp ? val.toFixed(1) : Math.round(val)) + unit;
    }

    function thermalBadge(c) {
      if (c === null || c === undefined) return { text: t('tempNa'), cls: 'b-off' };
      if (c < 50) return { text: t('tempCool'), cls: 'b-cool' };
      if (c < 70) return { text: t('tempNormal'), cls: 'b-norm' };
      if (c < 85) return { text: t('tempWarm'), cls: 'b-warm' };
      return { text: t('tempHot'), cls: 'b-hot' };
    }

    function kvProfile() {
      const kv = lastTuning?.kv_cache_type || 'f16';
      if (kv === 'q4_0') return { kv, mult: 1.06, headroom: 0.35 };
      if (kv === 'q8_0') return { kv, mult: 1.10, headroom: 0.35 };
      return { kv, mult: 1.18, headroom: 0.75 };
    }

    function fitBadge(freeGb, needGb) {
      const { headroom } = kvProfile();
      if (freeGb >= needGb + headroom) return `<span class="badge b-cool">${t('fitOk')}</span>`;
      if (freeGb + 2.0 >= needGb) return `<span class="badge b-warm">${t('fitSwap')}</span>`;
      return `<span class="badge b-hot">${t('fitLow')}</span>`;
    }

    function drawChart() {
      const svg = $('ramChart');
      if (!svg || ramHistory.length < 2) return;
      const pts = ramHistory.map((v, i) => {
        const x = (i / (ramHistory.length - 1)) * 300;
        const y = 40 - (Math.min(100, Math.max(0, v)) / 100) * 35;
        return `${x.toFixed(1)},${y.toFixed(1)}`;
      }).join(' ');
      if (pts === lastChartPts && chartPoly && chartLine) return;
      lastChartPts = pts;
      if (!chartPoly || !chartLine || !svg.contains(chartPoly)) {
        const ns = 'http://www.w3.org/2000/svg';
        svg.textContent = '';
        chartPoly = document.createElementNS(ns, 'polygon');
        chartPoly.setAttribute('fill', 'rgba(10,132,255,0.16)');
        chartLine = document.createElementNS(ns, 'polyline');
        chartLine.setAttribute('fill', 'none');
        chartLine.setAttribute('stroke', '#0a84ff');
        chartLine.setAttribute('stroke-width', '1.8');
        svg.appendChild(chartPoly);
        svg.appendChild(chartLine);
      }
      chartPoly.setAttribute('points', `0,44 ${pts} 300,44`);
      chartLine.setAttribute('points', pts);
    }

    function renderPresetsUI() {
      if (!cfg) return;
      const savedPresets = cfg.presets.filter(p => p.id !== 'custom_live');
      document.getElementById('presetList').innerHTML = savedPresets.map(p => {
        const isActive = p.id === cfg.active_preset_id;
        const desc = p.mode === 'auto' ? t('presetAutoDesc')
          : p.mode === 'fixed' ? t('presetFixedDesc', { rpm: p.fixed_rpm })
          : `${p.sensor_name} (${p.start_temp}°C - ${p.max_temp}°C)`;
        const delBtn = p.id === 'auto' ? '' : `<button class="btn danger btn-sm" data-action="delete-preset" data-arg="${esc(p.id)}">${t('btnDelete')}</button>`;
        return `<div class="preset-item ${isActive ? 'active' : ''}" data-action="select-preset" data-arg="${esc(p.id)}">
          <div><strong>${esc(displayPresetName(p))}</strong><div class="muted">${esc(desc)}</div></div>
          <div class="u-s49">
            ${isActive ? `<span class="badge b-cool">${t('badgeActive')}</span>` : ''}
            ${delBtn}
          </div>
        </div>`;
      }).join('');

      const nonAuto = savedPresets.filter(p => p.mode !== 'auto');
      document.getElementById('pAiCoolPreset').innerHTML = nonAuto.length
        ? nonAuto.map(p => `<option value="${esc(p.id)}" ${p.id === cfg.ai_cool_preset_id ? 'selected' : ''}>${esc(displayPresetName(p))}</option>`).join('')
        : '<option value="">—</option>';
      const asMode = cfg.auto_switch_mode || (cfg.stress_auto_cool ? 'stress' : cfg.ai_auto_cool ? 'ai' : 'off');
      cfg.auto_switch_mode = asMode;
      document.querySelectorAll('[data-autoswitch]').forEach(btn => {
        const active = btn.getAttribute('data-autoswitch') === asMode;
        btn.classList.toggle('active', active);
        btn.setAttribute('aria-checked', active ? 'true' : 'false');
      });
      document.getElementById('autoPresetRow')?.classList.toggle('dimmed', asMode === 'off');

      const tgEnabled = cfg.thermal_guard_enabled !== false;
      cfg.thermal_guard_enabled = tgEnabled;
      const tgMode = cfg.thermal_guard_mode || 'soft';
      cfg.thermal_guard_mode = tgMode;
      const tgChk = document.getElementById('pThermalGuardEnabled');
      if (tgChk) tgChk.checked = tgEnabled;
      document.getElementById('thermalGuardSeg')?.classList.toggle('dimmed', !tgEnabled);
      document.querySelectorAll('[data-tguard]').forEach(btn => {
        const active = tgEnabled && btn.getAttribute('data-tguard') === tgMode;
        btn.classList.toggle('active', active);
        btn.setAttribute('aria-checked', active ? 'true' : 'false');
      });
      const tgFloorEl = document.getElementById('thermalGuardFloorLbl');
      if (tgFloorEl) tgFloorEl.textContent = tgEnabled ? t('lblGuardFloor') : t('lblGuardOffShort');
      const tgDescEl = document.getElementById('thermalGuardDesc');
      if (tgDescEl) {
        tgDescEl.textContent = !tgEnabled
          ? t('tgDescOff')
          : tgMode === 'balanced' ? t('tgDescBalanced') : tgMode === 'late' ? t('tgDescLate') : t('tgDescSoft');
      }

      const cpAs = document.getElementById('cockpitAutoSwitch');
      if (cpAs) {
        cpAs.textContent = asMode === 'ai' ? t('optAsAi') : asMode === 'stress' ? t('optAsStress') : t('optAsOff');
      }
      const cpTg = document.getElementById('cockpitThermalGuard');
      if (cpTg) {
        cpTg.textContent = !tgEnabled
          ? t('lblGuardOffShort')
          : tgMode === 'balanced' ? t('optTgBalanced') : tgMode === 'late' ? t('optTgLate') : t('optTgSoft');
      }

      const cur = cfg.presets.find(p => p.id === cfg.active_preset_id) || cfg.presets[0];
      const customBadge = document.getElementById('customLiveBadge');
      if (customBadge) customBadge.style.display = (cur && cur.id === 'custom_live') ? 'inline-flex' : 'none';
      if (cur) {
        document.getElementById('fanModeBadge').textContent = displayPresetName(cur);
        document.getElementById('fixedRpmSlider').value = cur.fixed_rpm;
        document.getElementById('fixedRpmNum').value = cur.fixed_rpm;
        document.getElementById('sensorStartTemp').value = cur.start_temp;
        document.getElementById('sensorMaxTemp').value = cur.max_temp;
        setEditorMode(cur.mode === 'sensor' ? 'sensor' : 'fixed');
      }
    }

    function buildDetailedReport(s) {
      const openPorts = s.ports.filter(p => p.open).map(p => `${p.name} (:${p.port}, ${p.latency_ms}ms)`).join(', ') || t('repNone');
      const enginesStr = s.engines.length ? s.engines.map(e => `${e.name} [${e.detail}]`).join(' | ') : t('repNoEngines');
      const loadedStr = s.ollama_loaded.length
        ? s.ollama_loaded.map(m => `${m.name} (RAM: ${fmtBytes(m.size)}, VRAM: ${fmtBytes(m.size_vram)})`).join(', ')
        : t('repNoModels');
      const fanStr = s.fans.length
        ? s.fans.map(f => `${f.name}: ${f.current_rpm} RPM (${f.min_rpm}-${f.max_rpm})`).join(', ')
        : t('repFanless');
      const topStr = s.top_procs.slice(0, 4).map((p, i) => `${i + 1}. ${p.name} (${fmtBytes(p.mem_bytes)})`).join(' · ');
      const tState = thermalBadge(s.cpu_temp_c).text;
      const activePresetObj = cfg ? cfg.presets.find(p => p.id === cfg.active_preset_id) : null;
      const activePreset = activePresetObj ? displayPresetName(activePresetObj) : t('pressureNormal');

      const pLv = pressureLevel(s.mem_pressure);
      let advice = t('repAdviceOk');
      if (pLv === 'crit' || s.ram_pct >= 88) advice = t('repAdviceRam');
      else if (s.cpu_temp_c && s.cpu_temp_c >= 85) advice = t('repAdviceTemp');

      const envLine = lastTuning
        ? `FlashAttn=${lastTuning.flash_attention ? 1 : 0} | KV=${lastTuning.kv_cache_type} | KeepAlive=${lastTuning.keep_alive} | MaxModels=${lastTuning.max_loaded_models} | Parallel=${lastTuning.num_parallel}`
        : '—';

      return [
        t('repTitle', { ver: appVersion }),
        `${t('repHw')}: ${s.chip_name} (${s.model_id || 'Mac'}) · ${s.os_version}`,
        `${t('repRam')}: ${s.ram_pct.toFixed(1)}% (${fmtBytes(s.used_mem)} / ${fmtBytes(s.total_mem)}) | ${t('freeLbl')}: ${fmtBytes(s.avail_mem)} | ${t('repPressure')}: ${pressureText(s.mem_pressure)}`,
        `${t('repSwapGpu')}: Swap ${fmtBytes(s.used_swap)} / ${fmtBytes(s.total_swap)} | GPU Wired Max: ${s.gpu_limit_gb.toFixed(1)} GB | CPU: ${Math.round(s.cpu_pct)}%`,
        `GPU Telemetry (${s.gpu_model || 'Apple Silicon GPU'}): Util ${(typeof s.gpu_utilization_pct === 'number') ? Math.round(s.gpu_utilization_pct) + '%' : 'N/A'} | Unified GPU Mem: ${(typeof s.gpu_unified_mem_bytes === 'number') ? fmtBytes(s.gpu_unified_mem_bytes) : 'N/A'}`,
        `${t('repStorage')}: ${t('ssdFreeLbl')} ${fmtBytes(s.ssd_avail)} / ${fmtBytes(s.ssd_total)}`,
        `${t('repTemp')}: CPU ${fmtTemp(s.cpu_temp_c)} (${tState}) | GPU ${fmtTemp(s.gpu_temp_c)} | SSD ${fmtTemp(s.ssd_temp_c)} | ${t('repSensorCnt')}: ${s.sensors.length}`,
        `${t('repCool')}: ${fanStr} | ${t('repProfile')}: ${activePreset}`,
        `${t('repEngines')}: ${enginesStr}`,
        `${t('repLoaded')}: ${loadedStr}`,
        `${t('repInstalled')}: ${t('repInstalledCnt', { n: s.installed_models.length })}`,
        `${t('repPorts')}: ${openPorts}`,
        `${t('repTuning')}: ${envLine}`,
        `${t('repTop')}: ${topStr || '—'}`,
        `${t('repAdvice')}: ${advice}`
      ].join('\n');
    }

    function sensorTempClass(tempC) {
      if (tempC >= 85) return 'num temp-hot';
      if (tempC >= 70) return 'num temp-warm';
      return 'num temp-norm';
    }

    function renderSensorTable(s) {
      setText('sensorCount', `${s.sensors.length} ${t('sensorsUnit')}`);
      setText('colTempUnit', `${t('colValue')} ${cfg?.use_fahrenheit ? '°F' : '°C'}`);
      const tbody = $('sensorBody');
      if (!tbody) return;
      if (s.sensors.length === 0) {
        if (prevSensorLayoutKey !== 'empty|' + langKey()) {
          prevSensorLayoutKey = 'empty|' + langKey();
          sensorValCells = [];
          prevSensorVals = [];
          prevSensorClasses = [];
          tbody.innerHTML = `<tr><td colspan="2" class="u-s12 muted">${t('noSensors')}</td></tr>`;
        }
        return;
      }

      let layoutKey = langKey();
      for (let i = 0; i < s.sensors.length; i++) {
        layoutKey += '|' + s.sensors[i].category + '\x1f' + s.sensors[i].name;
      }
      if (layoutKey !== prevSensorLayoutKey || sensorValCells.length !== s.sensors.length) {
        prevSensorLayoutKey = layoutKey;
        let html = '';
        let lastCat = '';
        for (const sn of s.sensors) {
          if (sn.category !== lastCat) {
            html += `<tr class="cat-row"><td colspan="2">${esc(displayCategory(sn.category))}</td></tr>`;
            lastCat = sn.category;
          }
          const cls = sensorTempClass(sn.temp_c);
          const ico = SENSOR_ICONS[sn.icon] || SENSOR_ICONS.cpu;
          html += `<tr><td><div class="sensor-name">${ico}<span>${esc(sn.name)}</span></div></td><td class="${cls}">${fmtTemp(sn.temp_c)}</td></tr>`;
        }
        tbody.innerHTML = html;
        sensorValCells = Array.from(tbody.querySelectorAll('td.num'));
        prevSensorVals = s.sensors.map(sn => fmtTemp(sn.temp_c));
        prevSensorClasses = s.sensors.map(sn => sensorTempClass(sn.temp_c));
        return;
      }

      for (let i = 0; i < s.sensors.length; i++) {
        const sn = s.sensors[i];
        const cell = sensorValCells[i];
        if (!cell) continue;
        const val = fmtTemp(sn.temp_c);
        if (prevSensorVals[i] !== val) {
          prevSensorVals[i] = val;
          cell.textContent = val;
        }
        const cls = sensorTempClass(sn.temp_c);
        if (prevSensorClasses[i] !== cls) {
          prevSensorClasses[i] = cls;
          cell.className = cls;
        }
      }
    }

    function renderCockpitTab(s) {
      setText('ramPct', s.ram_pct.toFixed(1) + '%');
      setText('ramDetail', `${fmtBytes(s.used_mem)} / ${fmtBytes(s.total_mem)}`);
      setText('ramFreeDetail', `${t('freeLbl')}: ${fmtBytes(s.avail_mem)}`);
      setText('swapVal', fmtBytes(s.used_swap));
      setText(
        'gpuUtilVal',
        (typeof s.gpu_utilization_pct === 'number' && Number.isFinite(s.gpu_utilization_pct))
          ? `${Math.round(s.gpu_utilization_pct)}%`
          : '—'
      );
      setText(
        'gpuUnifiedMemVal',
        (typeof s.gpu_unified_mem_bytes === 'number' && Number.isFinite(s.gpu_unified_mem_bytes))
          ? fmtBytes(s.gpu_unified_mem_bytes)
          : '—'
      );
      setText(
        'gpuUpdatedVal',
        (typeof s.gpu_updated_at_epoch === 'number')
          ? new Date(s.gpu_updated_at_epoch * 1000).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' })
          : '—'
      );
      setText('gpuVal', s.gpu_limit_gb.toFixed(0) + ' GB');
      setText('cpuVal', Math.round(s.cpu_pct) + '%');
      setText('ssdMini', `${t('ssdFreeLbl')}: ${fmtBytes(s.ssd_avail)} / ${fmtBytes(s.ssd_total)}`);

      const pLv = pressureLevel(s.mem_pressure);
      const pb = $('pressureBadge');
      if (pb) {
        setText('pressureBadge', pressureText(s.mem_pressure));
        const pbCls = 'badge ' + (pLv === 'crit' ? 'b-hot' : pLv === 'warn' ? 'b-warm' : pLv === 'norm' ? 'b-cool' : 'b-norm');
        if (pb.className !== pbCls) pb.className = pbCls;
      }

      drawChart();

      setText('bigTemp', fmtTemp(s.cpu_temp_c));
      const tb = thermalBadge(s.cpu_temp_c);
      const tsEl = $('tempState');
      if (tsEl) {
        setText('tempState', tb.text);
        const tsCls = 'temp-state ' + tb.cls;
        if (tsEl.className !== tsCls) tsEl.className = tsCls;
      }
      setText('gpuTempMini', `GPU: ${fmtTemp(s.gpu_temp_c)}`);

      if (s.fans.length > 0) {
        const f = s.fans[0];
        setText('fanName', f.name);
        setText('fanRpm', `${f.current_rpm} RPM`);
        setText('fanRange', `${f.min_rpm} — ${f.max_rpm} RPM`);
      } else {
        setText('fanName', t('fanlessShort'));
        setText('fanModeBadge', t('fanlessBadge'));
        setText('fanRpm', '0 RPM');
        setText('fanRange', t('fanlessBadge'));
      }

      const unloadBtn = $('unloadBtn');
      if (unloadBtn) unloadBtn.disabled = s.ollama_loaded.length === 0;
      const cleanTotal = s.cleanable_apps.reduce((a, b) => a + b.mem_bytes, 0) + s.ollama_loaded.reduce((a, b) => a + b.size, 0);
      const cleanBtn = $('cleanMemBtn');
      if (cleanBtn) cleanBtn.disabled = s.cleanable_apps.length === 0 && s.ollama_loaded.length === 0;
      setText(
        'cleanMemBtn',
        cleanTotal > 0 ? `${t('btnCleanMem')} (~${fmtBytes(cleanTotal)})` : t('btnCleanMem')
      );

      setHtml(
        'enginesList',
        s.engines.length
          ? s.engines.map(e => `<div class="row"><strong>${esc(e.name)}</strong><span class="badge ${e.active_workload ? 'b-cool' : 'b-norm'}">${esc(e.detail)}</span></div>`).join('')
          : `<div class="muted">${t('noEngines')}</div>`
      );

      setText('cleanPreviewNote', cfg?.hide_system_procs ? t('sysHidden') : t('sysAll'));
      setHtml(
        'topAppsList',
        s.top_procs.map((p, i) => `
        <div class="row">
          <span>${i + 1}. ${esc(p.name)}</span>
          <div class="u-s50">
            <strong>${fmtBytes(p.mem_bytes)}</strong>
            ${p.can_close ? `<button class="btn btn-sm" data-action="close-app" data-arg="${esc(p.name)}">${t('btnQuit')}</button>` : ''}
          </div>
        </div>`).join('')
      );

      renderSensorTable(s);
    }

    function renderFanTab(s) {
      const hasFans = s.fans.length > 0;
      const fanlessEl = $('fanlessBanner');
      if (fanlessEl) fanlessEl.style.display = hasFans ? 'none' : 'flex';
      const helperEl = $('fanHelperBanner');
      if (helperEl) helperEl.style.display = (hasFans && !s.fan_helper_ready) ? 'flex' : 'none';
      const enableBtn = $('btnEnableFan');
      if (enableBtn) enableBtn.disabled = !hasFans;
      const removeEl = $('btnRemoveHelper');
      if (removeEl) removeEl.style.display = (s.fan_helper_installed || s.fan_helper_ready) ? 'inline-flex' : 'none';

      const sb = $('fanSafetyBanner');
      const sbText = $('fanSafetyBannerText');
      const tState = s.fan_thermal_state || (s.fan_safety_override ? 'emergency' : 'normal');
      if (sb && sbText) {
        if (hasFans && tState !== 'normal') {
          sb.style.display = 'flex';
          if (tState === 'sensor_fault') {
            sb.className = 'banner warn';
            setText('fanSafetyBannerText', t('bannerSensorFault'));
          } else if (tState === 'helper_error') {
            sb.className = 'banner warn';
            setText('fanSafetyBannerText', t('bannerHelperError'));
          } else {
            sb.className = 'banner ' + (tState === 'emergency' ? 'warn' : tState === 'ramping' ? 'amber' : 'info');
            setHtml(
              'fanSafetyBannerText',
              tState === 'emergency' ? t('bannerEmergencyHtml') : tState === 'ramping' ? t('bannerRampingHtml') : t('bannerHoldingHtml')
            );
          }
        } else {
          sb.style.display = 'none';
        }
      }

      const boostBadge = $('aiBoostBadge');
      if (boostBadge) {
        const asArmed = cfg && cfg.auto_switch_mode && cfg.auto_switch_mode !== 'off';
        setText('aiBoostBadge', s.fan_ai_boost_active ? t('boostActive') : (asArmed ? t('boostReady') : t('boostOff')));
        const bCls = 'badge ' + (s.fan_ai_boost_active ? 'b-cool' : 'b-off');
        if (boostBadge.className !== bCls) boostBadge.className = bCls;
      }

      if (s.fans.length > 0) {
        const f = s.fans[0];
        setText('fanEditorRange', `${f.min_rpm} — ${f.current_rpm} — ${f.max_rpm} RPM`);
        const slider = $('fixedRpmSlider');
        const num = $('fixedRpmNum');
        if (slider && Number(slider.min) !== f.min_rpm) slider.min = f.min_rpm;
        if (slider && Number(slider.max) !== f.max_rpm) slider.max = f.max_rpm;
        if (num && Number(num.min) !== f.min_rpm) num.min = f.min_rpm;
        if (num && Number(num.max) !== f.max_rpm) num.max = f.max_rpm;
      } else {
        setText('fanEditorRange', t('fanlessBadge'));
      }

      const sel = $('sensorTargetSelect');
      if (sel && s.sensors.length > 0 && sel.options.length !== s.sensors.length) {
        const prevVal = sel.value || (cfg?.presets.find(p => p.id === cfg.active_preset_id)?.sensor_name) || 'CPU Core Average';
        sel.innerHTML = s.sensors.map(sn => `<option value="${esc(sn.name)}">${esc(sn.name)}</option>`).join('');
        sel.value = prevVal;
      }
    }

    function renderModelsTab(s) {
      const loadedBytes = s.ollama_loaded.reduce((a, b) => a + b.size, 0);
      const freeGb = (s.avail_mem + loadedBytes) / (1024 ** 3);
      const kvp = kvProfile();
      const effEl = $('effFreeBadge');
      if (effEl) {
        setText('effFreeBadge', `${t('availLbl')}: ${freeGb.toFixed(1)} GB (${kvp.kv})`);
        const tip = t('fitTooltip', { kv: kvp.kv, mult: kvp.mult.toFixed(2) });
        if (effEl.title !== tip) effEl.title = tip;
      }

      const tiers = [['3B–4B (Q4 ~2.8 GB)', 2.8], ['7B–8B (Q4 ~5.5 GB)', 5.5], ['12B–14B (Q4 ~9.0 GB)', 9.0], ['24B–32B (Q4 ~19 GB)', 19.0]];
      setHtml('tierList', tiers.map(([l, r]) => `<div class="row"><span>${l}</span>${fitBadge(freeGb, r)}</div>`).join(''));
      const catalog = [
        ['Llama 3.2 3B / Qwen 2.5 3B', '2.2 GB', 2.6],
        ['Phi-4 Mini / Gemma 3 4B', '3.1 GB', 3.6],
        ['DeepSeek-R1 8B / Llama 3.1 8B', '4.9 GB', 5.8],
        ['Qwen 2.5 Coder 7B', '4.7 GB', 5.5],
        ['Gemma 3/4 12B / Qwen 14B', '8.2 GB', 9.0],
        ['Mistral Small 24B / Qwen 32B', '17.5 GB', 19.5]
      ];
      setHtml(
        'catalogList',
        catalog.map(([name, sz, need]) =>
          `<div class="row"><div><strong>${name}</strong> <span class="muted">(${sz})</span></div>${fitBadge(freeGb, need)}</div>`
        ).join('')
      );
      setHtml(
        'installedList',
        s.installed_models.length
          ? s.installed_models.map(m => {
              const needGb = (m.size / (1024 ** 3)) * kvp.mult;
              return `<div class="row"><div><strong>${esc(m.name)}</strong> <span class="muted">(${fmtBytes(m.size)})</span></div><div class="row-actions">${fitBadge(freeGb, needGb)}<button class="btn btn-sm" data-action="copy-ollama" data-arg="${esc(m.name)}">${t('btnCmd')}</button></div></div>`;
            }).join('')
          : `<div class="muted">${t('noInstalledModels')}</div>`
      );
    }

    function renderDebugTab(s) {
      setHtml(
        'portList',
        s.ports.map(p =>
          `<div class="row"><span><strong>${esc(p.name)}</strong> <span class="muted">(:${p.port})</span></span><span class="badge ${p.open ? 'b-cool' : 'b-off'}">${p.open ? t('portOpen', { ms: p.latency_ms }) : t('portClosed')}</span></div>`
        ).join('')
      );
      lastReport = buildDetailedReport(s);
      setText('debugReport', lastReport);
      const pLv = pressureLevel(s.mem_pressure);
      const rh = $('reportHealth');
      if (rh) {
        if (pLv === 'crit' || (s.cpu_temp_c && s.cpu_temp_c >= 85)) {
          setText('reportHealth', t('healthCrit'));
          if (rh.className !== 'badge b-hot') rh.className = 'badge b-hot';
        } else if (pLv === 'warn' || (s.cpu_temp_c && s.cpu_temp_c >= 70)) {
          setText('reportHealth', t('healthWarn'));
          if (rh.className !== 'badge b-warm') rh.className = 'badge b-warm';
        } else {
          setText('reportHealth', t('healthOk'));
          if (rh.className !== 'badge b-cool') rh.className = 'badge b-cool';
        }
      }
    }

    function renderPrefsTab(s) {
      const autoStart = $('pAutoStart');
      if (autoStart && autoStart.checked !== s.launch_at_login) {
        autoStart.checked = s.launch_at_login;
      }
    }

    function renderActiveTab(s) {
      if (activeTab === 'cockpit') renderCockpitTab(s);
      else if (activeTab === 'fan') renderFanTab(s);
      else if (activeTab === 'models') renderModelsTab(s);
      else if (activeTab === 'debug') renderDebugTab(s);
      else if (activeTab === 'prefs') renderPrefsTab(s);
    }

    function renderSnapshot(s) {
      lastSnap = s;
      const memGb = Math.round(s.total_mem / (1024 ** 3));
      setText('chipPill', `${s.chip_name} · ${memGb} GB`);

      const legacyBanner = $('legacyHelperStartupBanner');
      if (legacyBanner) {
        legacyBanner.style.display = s.fan_helper_outdated ? 'flex' : 'none';
      }

      ramHistory.push(s.ram_pct);
      if (ramHistory.length > 35) ramHistory.shift();

      renderActiveTab(s);
      setText('liveStatus', `${t('liveLbl')} · ${cfg?.refresh_secs || 3}s · ${new Date().toLocaleTimeString()}`);
    }

    // ---- HIG CONFIRMATION FLOWS ----
    function openCleanModal() {
      if (!lastSnap) return;
      lastFocusedBeforeModal = document.activeElement;
      const box = document.getElementById('cleanModalList');
      if (lastSnap.cleanable_apps.length === 0) {
        box.innerHTML = `<div class="muted">${t('cleanNone')}</div>`;
      } else {
        box.innerHTML = lastSnap.cleanable_apps.map(a => `
          <label class="u-s51 row">
            <span class="u-s50">
              <input type="checkbox" class="clean-app-chk" value="${esc(a.name)}" />
              <strong>${esc(a.name)}</strong>
            </span>
            <span class="muted">${fmtBytes(a.mem_bytes)}</span>
          </label>`).join('');
      }
      document.getElementById('cleanUnloadModels').checked = false;
      document.getElementById('cleanModal').classList.add('open');
    }

    async function confirmCleanMemory() {
      const apps = Array.from(document.querySelectorAll('.clean-app-chk:checked')).map(el => el.value);
      const unloadModels = document.getElementById('cleanUnloadModels').checked;
      closeModals();
      if (apps.length === 0 && !unloadModels) return;

      const fb = document.getElementById('cleanFeedback');
      fb.textContent = t('cleanRunning');
      try {
        const res = await invoke('clean_memory', { apps, unloadModels });
        const parts = [];
        if (res.closed_apps.length) parts.push(t('cleanClosedApps', { n: res.closed_apps.length, list: res.closed_apps.join(', ') }));
        if (res.unloaded_models) parts.push(t('cleanUnloaded', { n: res.unloaded_models }));
        if (res.reclaimed_bytes > 0) parts.push(t('cleanReclaimed', { size: fmtBytes(res.reclaimed_bytes) }));
        fb.textContent = parts.length ? parts.join(' · ') : t('cleanNothingLeft');
        await refreshAll();
      } catch (e) {
        console.error(e);
        fb.textContent = String(e);
      }
      setTimeout(() => fb.textContent = '', 5000);
    }

    function openFanPermModal() {
      lastFocusedBeforeModal = document.activeElement;
      const ack = document.getElementById('fanRiskAck');
      const allowBtn = document.getElementById('btnAllowHelper');
      if (ack) ack.checked = false;
      if (allowBtn) allowBtn.disabled = true;
      document.getElementById('fanPermModal').classList.add('open');
    }

    async function confirmEnableFanHelper() {
      const ack = document.getElementById('fanRiskAck');
      if (ack && !ack.checked) return;
      closeModals();
      const msg = document.getElementById('fanMsg');
      msg.textContent = t('msgWaitAdmin');
      try {
        await invoke('install_fan_helper');
        msg.textContent = t('msgHelperReady');
        await refreshAll(true);
      } catch (e) {
        msg.textContent = t('msgHelperErr', { err: e });
      }
    }

    // ---- ACTIONS ----
    let refreshInFlight = false;
    async function refreshAll(force = false) {
      if (refreshInFlight) return;
      refreshInFlight = true;
      try { renderSnapshot(await invoke('get_snapshot', { force: Boolean(force) })); }
      catch (e) { console.error(e); }
      finally { refreshInFlight = false; }
    }
    function restartTimer() {
      if (timer) clearInterval(timer);
      timer = setInterval(() => {
        if (!document.hidden) refreshAll(false);
      }, Math.max(2, cfg?.refresh_secs || 3) * 1000);
    }
    document.addEventListener('visibilitychange', () => {
      if (!document.hidden) refreshAll(false);
    });
    async function closeOneApp(name) {
      try { await invoke('quit_single_app', { appName: name }); await refreshAll(true); }
      catch (e) { console.error(e); }
    }
    async function unloadOllama() {
      try { await invoke('unload_ollama'); await refreshAll(true); }
      catch (e) { console.error(e); }
    }

    // ---- FAN CONTROL ----
    function updateEditorSummaries() {
      const rpm = document.getElementById('fixedRpmNum')?.value || '1500';
      const s = document.getElementById('sensorStartTemp')?.value || '52';
      const m = document.getElementById('sensorMaxTemp')?.value || '78';
      const fEl = document.getElementById('fixedSummary');
      const sEl = document.getElementById('sensorSummary');
      if (fEl) fEl.textContent = `${rpm} RPM`;
      if (sEl) sEl.textContent = `${s}–${m}°C`;
    }
    function setEditorMode(mode) {
      const isSensor = mode === 'sensor';
      const fmS = document.getElementById('fmSensor');
      const fmF = document.getElementById('fmFixed');
      if (fmS) fmS.checked = isSensor;
      if (fmF) fmF.checked = !isSensor;
      document.getElementById('accFixed')?.classList.toggle('open', !isSensor);
      document.getElementById('accSensor')?.classList.toggle('open', isSensor);
      updateEditorSummaries();
    }
    function syncFixedFromSlider() {
      document.getElementById('fixedRpmNum').value = document.getElementById('fixedRpmSlider').value;
      setEditorMode('fixed');
    }
    function syncFixedFromNum() {
      document.getElementById('fixedRpmSlider').value = document.getElementById('fixedRpmNum').value;
      setEditorMode('fixed');
    }
    async function disableFanHelper() {
      try {
        await invoke('uninstall_fan_helper');
      } catch (err) {
        showFanMsg(String(err || 'Helper error'));
      }
      await refreshAll(true);
    }
    async function persistConfig(nextCfg) {
      try {
        await invoke('save_config', { newCfg: nextCfg });
        return true;
      } catch (err) {
        showFanMsg(`${t('msgSaveErr')}: ${String(err)}`);
        cfg = await invoke('get_config').catch(() => cfg);
        renderPresetsUI();
        return false;
      }
    }
    let fanMsgTimer = null;
    function showFanMsg(text) {
      const el = document.getElementById('fanMsg');
      if (fanMsgTimer) clearTimeout(fanMsgTimer);
      el.textContent = text;
      if (text) fanMsgTimer = setTimeout(() => { el.textContent = ''; }, 3500);
    }
    async function selectPreset(id) {
      cfg.active_preset_id = id;
      if (!(await persistConfig(cfg))) return;
      renderPresetsUI();
      if (id !== 'auto' && !lastSnap?.fan_helper_ready) {
        showFanMsg(t('msgCustomNeedHelper'));
      } else {
        showFanMsg('');
      }
      setTimeout(refreshAll, 700);
    }

    async function resetFanDefaults() {
      cfg.presets = [
        { id: 'auto', name: 'Otomatik (macOS)', mode: 'auto', fixed_rpm: 1000, sensor_name: 'CPU Core Average', start_temp: 55, max_temp: 82, builtin: true },
        { id: 'quiet', name: 'Sessiz (1500 RPM)', mode: 'fixed', fixed_rpm: 1500, sensor_name: 'CPU Core Average', start_temp: 55, max_temp: 82, builtin: true },
        { id: 'ai_cool', name: 'Dengeli Eğri (52-78°C)', mode: 'sensor', fixed_rpm: 3000, sensor_name: 'CPU Core Average', start_temp: 52, max_temp: 78, builtin: true },
        { id: 'max', name: 'Tam Patlama (Maksimum)', mode: 'fixed', fixed_rpm: 4900, sensor_name: 'CPU Core Average', start_temp: 50, max_temp: 75, builtin: true }
      ];
      cfg.active_preset_id = 'auto';
      cfg.ai_cool_preset_id = 'ai_cool';
      if (!(await persistConfig(cfg))) return;
      renderPresetsUI();
      showFanMsg(t('msgResetDefaults'));
      setTimeout(refreshAll, 700);
    }
    async function deletePreset(id) {
      const removed = cfg.presets.find(p => p.id === id);
      cfg.presets = cfg.presets.filter(p => p.id !== id);
      if (cfg.active_preset_id === id) cfg.active_preset_id = 'auto';
      if (cfg.ai_cool_preset_id === id) {
        cfg.ai_cool_preset_id = cfg.presets.find(p => p.mode !== 'auto')?.id || 'ai_cool';
      }
      if (!(await persistConfig(cfg))) return;
      renderPresetsUI();
      showFanMsg(removed ? t('msgProfileDeleted', { name: displayPresetName(removed) }) : '');
      setTimeout(refreshAll, 600);
    }
    function readEditorMode() {
      const mode = document.querySelector('input[name="fanMode"]:checked')?.value || 'fixed';
      return {
        mode,
        fixed_rpm: Number(document.getElementById('fixedRpmNum').value) || 2400,
        sensor_name: document.getElementById('sensorTargetSelect').value || 'CPU Core Average',
        start_temp: Number(document.getElementById('sensorStartTemp').value) || 52,
        max_temp: Number(document.getElementById('sensorMaxTemp').value) || 78
      };
    }
    async function applyCustomFanNow() {
      const ed = readEditorMode();
      if (ed.mode === 'auto') {
        await selectPreset('auto');
        showFanMsg(t('msgAutoApplied'));
        return;
      }
      const existing = cfg.presets.find(p => p.id === 'custom_live');
      const item = {
        id: 'custom_live',
        name: ed.mode === 'fixed'
          ? t('customFixedName', { rpm: ed.fixed_rpm })
          : t('customSensorName', { s: ed.start_temp, m: ed.max_temp }),
        ...ed,
        builtin: false
      };
      if (existing) Object.assign(existing, item);
      else cfg.presets.push(item);
      cfg.active_preset_id = 'custom_live';
      if (!(await persistConfig(cfg))) return;
      renderPresetsUI();
      showFanMsg(lastSnap?.fan_helper_ready ? t('msgCustomApplied') : t('msgCustomNeedHelper'));
      setTimeout(refreshAll, 700);
    }
    function openPresetModal() {
      lastFocusedBeforeModal = document.activeElement;
      const ed = readEditorMode();
      const desc = ed.mode === 'auto'
        ? t('sumAuto')
        : ed.mode === 'fixed'
          ? t('sumFixed', { rpm: ed.fixed_rpm })
          : t('sumSensor', { sensor: ed.sensor_name, s: ed.start_temp, m: ed.max_temp });
      document.getElementById('presetSummary').textContent = desc;
      document.getElementById('modalPresetName').value = '';
      document.getElementById('presetModalErr').textContent = '';
      document.getElementById('presetModal').classList.add('open');
      setTimeout(() => document.getElementById('modalPresetName').focus(), 50);
    }
    async function confirmSavePreset() {
      const name = document.getElementById('modalPresetName').value.trim();
      if (!name) {
        document.getElementById('presetModalErr').textContent = t('errProfileName');
        return;
      }
      const ed = readEditorMode();
      const id = 'p_' + Date.now();
      cfg.presets.push({ id, name, ...ed, builtin: false });
      cfg.active_preset_id = id;
      closeModals();
      if (!(await persistConfig(cfg))) return;
      renderPresetsUI();
      showFanMsg(t('msgProfileCreated', { name }));
      setTimeout(refreshAll, 700);
    }
    async function setAutoSwitchMode(mode) {
      cfg.auto_switch_mode = mode;
      cfg.ai_auto_cool = mode === 'ai';
      cfg.stress_auto_cool = mode === 'stress';
      renderPresetsUI();
      if (!(await persistConfig(cfg))) return;
      refreshAll();
    }
    async function toggleThermalGuard(enabled) {
      cfg.thermal_guard_enabled = enabled;
      renderPresetsUI();
      if (!(await persistConfig(cfg))) return;
      refreshAll();
    }
    async function setThermalGuardMode(mode) {
      cfg.thermal_guard_enabled = true;
      cfg.thermal_guard_mode = mode;
      renderPresetsUI();
      if (!(await persistConfig(cfg))) return;
      refreshAll();
    }
    async function persistFanAutomation() {
      cfg.ai_cool_preset_id = document.getElementById('pAiCoolPreset').value || 'ai_cool';
      if (!(await persistConfig(cfg))) return;
      refreshAll();
    }

    // ---- PREFS & TUNING ----
    async function loadPrefs() {
      const savedTheme = localStorage.getItem('exis_theme') || localStorage.getItem('lag_theme') || 'system';
      applyTheme(savedTheme);
      document.getElementById('pTheme').value = savedTheme;

      try { cfg = await invoke('get_config'); } catch (e) { console.error(e); return; }
      document.getElementById('pDock').checked = cfg.show_dock_icon;
      document.getElementById('pHideSys').checked = cfg.hide_system_procs;
      document.getElementById('pRefresh').value = String(cfg.refresh_secs);
      document.getElementById('pSwap').value = String(cfg.swap_alert_gb);
      document.getElementById('pLang').value = cfg.lang;
      document.getElementById('pFahr').checked = cfg.use_fahrenheit;
      document.getElementById('pPrecise').checked = cfg.precise_temp;
      document.getElementById('pBarRam').checked = cfg.bar_show_ram;
      document.getElementById('pBarTemp').checked = cfg.bar_show_temp;
      document.getElementById('pBarFan').checked = cfg.bar_show_fan;
      document.getElementById('pBarAi').checked = cfg.bar_show_ai;
      applyLang();
      restartTimer();
    }
    async function persistPrefs() {
      cfg.lang = document.getElementById('pLang').value;
      cfg.refresh_secs = Number(document.getElementById('pRefresh').value);
      cfg.swap_alert_gb = Number(document.getElementById('pSwap').value);
      cfg.hide_system_procs = document.getElementById('pHideSys').checked;
      cfg.use_fahrenheit = document.getElementById('pFahr').checked;
      cfg.precise_temp = document.getElementById('pPrecise').checked;
      cfg.show_dock_icon = document.getElementById('pDock').checked;
      cfg.bar_show_ram = document.getElementById('pBarRam').checked;
      cfg.bar_show_temp = document.getElementById('pBarTemp').checked;
      cfg.bar_show_fan = document.getElementById('pBarFan').checked;
      cfg.bar_show_ai = document.getElementById('pBarAi').checked;
      if (!(await persistConfig(cfg))) return;
      applyLang();
      restartTimer();
      refreshAll();
    }
    async function toggleAutoStart(val) {
      try { await invoke('set_launch_at_login', { enable: val }); }
      catch (e) { console.error(e); }
    }
    function applyTuningToUI(tCfg) {
      lastTuning = tCfg;
      document.getElementById('flashAttn').checked = tCfg.flash_attention;
      document.getElementById('kvCache').value = tCfg.kv_cache_type;
      document.getElementById('keepAlive').value = tCfg.keep_alive;
      document.getElementById('maxModels').value = tCfg.max_loaded_models;
      document.getElementById('numParallel').value = tCfg.num_parallel;
      const restoreBtn = document.getElementById('btnRestoreOllamaPlist');
      if (restoreBtn) restoreBtn.disabled = !tCfg.has_plist_backup;
      renderEnvVerify(tCfg);
    }
    async function loadTuning() {
      try {
        const tCfg = await invoke('get_ollama_tuning');
        applyTuningToUI(tCfg);
      } catch (e) { console.error(e); }
    }
    function renderEnvVerify(tCfg) {
      document.getElementById('envVerify').textContent = [
        `OLLAMA_FLASH_ATTENTION   = ${tCfg.flash_attention ? '1' : '0'}`,
        `OLLAMA_KV_CACHE_TYPE     = ${tCfg.kv_cache_type}`,
        `OLLAMA_KEEP_ALIVE        = ${tCfg.keep_alive}`,
        `OLLAMA_MAX_LOADED_MODELS = ${tCfg.max_loaded_models}`,
        `OLLAMA_NUM_PARALLEL      = ${tCfg.num_parallel}`
      ].join('\n');
    }
    async function saveTuning(restart) {
      try {
        const tCfg = await invoke('set_ollama_tuning', {
          tuning: {
            flash_attention: document.getElementById('flashAttn').checked,
            kv_cache_type: document.getElementById('kvCache').value,
            keep_alive: document.getElementById('keepAlive').value,
            max_loaded_models: document.getElementById('maxModels').value,
            num_parallel: document.getElementById('numParallel').value
          },
          restartOllama: restart
        });
        applyTuningToUI(tCfg);
        if (lastSnap) renderSnapshot(lastSnap);
        document.getElementById('tuningMsg').textContent = restart ? t('msgSavedRestarted') : t('msgSavedOnly');
      } catch (e) {
        console.error(e);
        document.getElementById('tuningMsg').textContent = String(e);
      }
      setTimeout(() => document.getElementById('tuningMsg').textContent = '', 3500);
    }
    async function restoreOllamaBackup() {
      try {
        const tCfg = await invoke('restore_ollama_plist_backup', { restartOllama: true });
        applyTuningToUI(tCfg);
        if (lastSnap) renderSnapshot(lastSnap);
        document.getElementById('tuningMsg').textContent = t('msgRestoredPlist');
      } catch (e) {
        console.error(e);
        document.getElementById('tuningMsg').textContent = String(e);
      }
      setTimeout(() => document.getElementById('tuningMsg').textContent = '', 3500);
    }
    async function ctrlOllama(action) {
      try { await invoke('control_ollama', { action }); } catch (e) { console.error(e); }
      setTimeout(refreshAll, 1200);
    }
    async function copyFullReport() {
      try {
        if (lastSnap) lastReport = buildDetailedReport(lastSnap);
        await invoke('copy_text', { text: lastReport });
        document.getElementById('copyMsg').textContent = t('msgCopiedReport');
      } catch (e) {
        console.error(e);
        document.getElementById('copyMsg').textContent = String(e);
      }
      setTimeout(() => document.getElementById('copyMsg').textContent = '', 2500);
    }
    async function copyCmd(cmd) {
      try { await invoke('copy_text', { text: cmd }); } catch (e) { console.error(e); }
    }

    // ---- NATIVE MACOS KEYBOARD SHORTCUTS ----
    window.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') { closeModals(); return; }
      if (!e.metaKey) return;
      const tabs = ['cockpit', 'fan', 'models', 'tuning', 'debug', 'prefs'];
      if (e.key === ',') { e.preventDefault(); openTab('prefs'); }
      else if (e.key.toLowerCase() === 'w') { e.preventDefault(); invoke('hide_window').catch(console.error); }
      else if (e.key.toLowerCase() === 'r') { e.preventDefault(); refreshAll(true); }
      else if (e.key >= '1' && e.key <= '6') { e.preventDefault(); openTab(tabs[Number(e.key) - 1]); }
    });

    listen('open-tab', (e) => openTab(e.payload));
    listen('open-clean-modal', async () => { openTab('cockpit'); await refreshAll(true); openCleanModal(); });
    listen('force-refresh', async () => { await loadPrefs(); await refreshAll(true); });

    (async () => {
      try {
        const v = await invoke('get_app_version');
        if (typeof v === 'string' && v.trim()) appVersion = v.trim();
      } catch (_) {}
      await loadPrefs();
      await loadTuning();
      await refreshAll(true);
    })();

document.addEventListener('click', (e) => {
  const el = e.target.closest('[data-action]');
  if (!el) return;
  const action = el.dataset.action;
  const arg = el.dataset.arg || '';
  if (action === 'delete-preset') {
    e.stopPropagation();
    deletePreset(arg);
  } else if (action === 'select-preset') {
    selectPreset(arg);
  } else if (action === 'close-app') {
    closeOneApp(arg);
  } else if (action === 'copy-ollama') {
    copyCmd('ollama run ' + arg);
  }
});

// === EXIS CSP-STRICT DOM BINDINGS ===
(function initStrictDomBindings() {
  function bindAll() {
    { const el = document.querySelector('[data-ev="ev-1"]'); if (el) el.addEventListener('click', function(event) { openTab('cockpit'); }); }
    { const el = document.querySelector('[data-ev="ev-2"]'); if (el) el.addEventListener('click', function(event) { openTab('fan'); }); }
    { const el = document.querySelector('[data-ev="ev-3"]'); if (el) el.addEventListener('click', function(event) { openTab('models'); }); }
    { const el = document.querySelector('[data-ev="ev-4"]'); if (el) el.addEventListener('click', function(event) { openTab('tuning'); }); }
    { const el = document.querySelector('[data-ev="ev-5"]'); if (el) el.addEventListener('click', function(event) { openTab('debug'); }); }
    { const el = document.querySelector('[data-ev="ev-6"]'); if (el) el.addEventListener('click', function(event) { openTab('prefs'); }); }
    { const el = document.querySelector('[data-ev="ev-7"]'); if (el) el.addEventListener('click', function(event) { unloadOllama(); }); }
    { const el = document.querySelector('[data-ev="ev-8"]'); if (el) el.addEventListener('click', function(event) { openCleanModal(); }); }
    { const el = document.querySelector('[data-ev="ev-9"]'); if (el) el.addEventListener('click', function(event) { openFanPermModal(); }); }
    { const el = document.querySelector('[data-ev="ev-10"]'); if (el) el.addEventListener('click', function(event) { setEditorMode('fixed'); }); }
    { const el = document.querySelector('[data-ev="ev-11"]'); if (el) el.addEventListener('click', function(event) { event.stopPropagation(); }); }
    { const el = document.querySelector('[data-ev="ev-12"]'); if (el) el.addEventListener('change', function(event) { setEditorMode('fixed'); }); }
    { const el = document.querySelector('[data-ev="ev-13"]'); if (el) el.addEventListener('input', function(event) { syncFixedFromSlider(); }); }
    { const el = document.querySelector('[data-ev="ev-14"]'); if (el) el.addEventListener('input', function(event) { syncFixedFromNum(); }); }
    { const el = document.querySelector('[data-ev="ev-15"]'); if (el) el.addEventListener('click', function(event) { setEditorMode('sensor'); }); }
    { const el = document.querySelector('[data-ev="ev-16"]'); if (el) el.addEventListener('click', function(event) { event.stopPropagation(); }); }
    { const el = document.querySelector('[data-ev="ev-17"]'); if (el) el.addEventListener('change', function(event) { setEditorMode('sensor'); }); }
    { const el = document.querySelector('[data-ev="ev-18"]'); if (el) el.addEventListener('input', function(event) { updateEditorSummaries(); }); }
    { const el = document.querySelector('[data-ev="ev-19"]'); if (el) el.addEventListener('input', function(event) { updateEditorSummaries(); }); }
    { const el = document.querySelector('[data-ev="ev-20"]'); if (el) el.addEventListener('click', function(event) { applyCustomFanNow(); }); }
    { const el = document.querySelector('[data-ev="ev-21"]'); if (el) el.addEventListener('click', function(event) { openPresetModal(); }); }
    { const el = document.querySelector('[data-ev="ev-22"]'); if (el) el.addEventListener('click', function(event) { setAutoSwitchMode('off'); }); }
    { const el = document.querySelector('[data-ev="ev-23"]'); if (el) el.addEventListener('click', function(event) { setAutoSwitchMode('ai'); }); }
    { const el = document.querySelector('[data-ev="ev-24"]'); if (el) el.addEventListener('click', function(event) { setAutoSwitchMode('stress'); }); }
    { const el = document.querySelector('[data-ev="ev-25"]'); if (el) el.addEventListener('change', function(event) { persistFanAutomation(); }); }
    { const el = document.querySelector('[data-ev="ev-26"]'); if (el) el.addEventListener('change', function(event) { toggleThermalGuard(this.checked); }); }
    { const el = document.querySelector('[data-ev="ev-27"]'); if (el) el.addEventListener('click', function(event) { setThermalGuardMode('soft'); }); }
    { const el = document.querySelector('[data-ev="ev-28"]'); if (el) el.addEventListener('click', function(event) { setThermalGuardMode('balanced'); }); }
    { const el = document.querySelector('[data-ev="ev-29"]'); if (el) el.addEventListener('click', function(event) { setThermalGuardMode('late'); }); }
    { const el = document.querySelector('[data-ev="ev-30"]'); if (el) el.addEventListener('click', function(event) { resetFanDefaults(); }); }
    { const el = document.querySelector('[data-ev="ev-31"]'); if (el) el.addEventListener('click', function(event) { disableFanHelper(); }); }
    { const el = document.querySelector('[data-ev="ev-32"]'); if (el) el.addEventListener('click', function(event) { refreshAll(true); }); }
    { const el = document.querySelector('[data-ev="ev-33"]'); if (el) el.addEventListener('click', function(event) { saveTuning(true); }); }
    { const el = document.querySelector('[data-ev="ev-34"]'); if (el) el.addEventListener('click', function(event) { saveTuning(false); }); }
    { const el = document.querySelector('[data-ev="ev-35"]'); if (el) el.addEventListener('click', function(event) { ctrlOllama('start'); }); }
    { const el = document.querySelector('[data-ev="ev-36"]'); if (el) el.addEventListener('click', function(event) { ctrlOllama('restart'); }); }
    { const el = document.querySelector('[data-ev="ev-37"]'); if (el) el.addEventListener('click', function(event) { ctrlOllama('stop'); }); }
    { const el = document.querySelector('[data-ev="ev-38"]'); if (el) el.addEventListener('click', function(event) { refreshAll(true); }); }
    { const el = document.querySelector('[data-ev="ev-39"]'); if (el) el.addEventListener('click', function(event) { invoke('open_activity_monitor').catch(console.error); }); }
    { const el = document.querySelector('[data-ev="ev-40"]'); if (el) el.addEventListener('click', function(event) { copyFullReport(); }); }
    { const el = document.querySelector('[data-ev="ev-41"]'); if (el) el.addEventListener('click', function(event) { openPrefTab('genel', this); }); }
    { const el = document.querySelector('[data-ev="ev-42"]'); if (el) el.addEventListener('click', function(event) { openPrefTab('sensor', this); }); }
    { const el = document.querySelector('[data-ev="ev-43"]'); if (el) el.addEventListener('click', function(event) { openPrefTab('menubar', this); }); }
    { const el = document.querySelector('[data-ev="ev-44"]'); if (el) el.addEventListener('change', function(event) { toggleAutoStart(this.checked); }); }
    { const el = document.querySelector('[data-ev="ev-45"]'); if (el) el.addEventListener('change', function(event) { persistPrefs(); }); }
    { const el = document.querySelector('[data-ev="ev-46"]'); if (el) el.addEventListener('change', function(event) { persistPrefs(); }); }
    { const el = document.querySelector('[data-ev="ev-47"]'); if (el) el.addEventListener('change', function(event) { changeTheme(this.value); }); }
    { const el = document.querySelector('[data-ev="ev-48"]'); if (el) el.addEventListener('change', function(event) { persistPrefs(); }); }
    { const el = document.querySelector('[data-ev="ev-49"]'); if (el) el.addEventListener('change', function(event) { persistPrefs(); }); }
    { const el = document.querySelector('[data-ev="ev-50"]'); if (el) el.addEventListener('change', function(event) { persistPrefs(); }); }
    { const el = document.querySelector('[data-ev="ev-51"]'); if (el) el.addEventListener('change', function(event) { persistPrefs(); }); }
    { const el = document.querySelector('[data-ev="ev-52"]'); if (el) el.addEventListener('change', function(event) { persistPrefs(); }); }
    { const el = document.querySelector('[data-ev="ev-53"]'); if (el) el.addEventListener('change', function(event) { persistPrefs(); }); }
    { const el = document.querySelector('[data-ev="ev-54"]'); if (el) el.addEventListener('change', function(event) { persistPrefs(); }); }
    { const el = document.querySelector('[data-ev="ev-55"]'); if (el) el.addEventListener('change', function(event) { persistPrefs(); }); }
    { const el = document.querySelector('[data-ev="ev-56"]'); if (el) el.addEventListener('change', function(event) { persistPrefs(); }); }
    { const el = document.querySelector('[data-ev="ev-57"]'); if (el) el.addEventListener('click', function(event) { invoke('hide_window').catch(console.error); }); }
    { const el = document.querySelector('[data-ev="ev-58"]'); if (el) el.addEventListener('click', function(event) { openTab('prefs'); }); }
    { const el = document.querySelector('[data-ev="ev-59"]'); if (el) el.addEventListener('click', function(event) { closeModals(); }); }
    { const el = document.querySelector('[data-ev="ev-60"]'); if (el) el.addEventListener('click', function(event) { confirmCleanMemory(); }); }
    { const el = document.querySelector('[data-ev="ev-61"]'); if (el) el.addEventListener('click', function(event) { closeModals(); }); }
    { const el = document.querySelector('[data-ev="ev-62"]'); if (el) el.addEventListener('click', function(event) { confirmEnableFanHelper(); }); }
    { const el = document.querySelector('[data-ev="ev-63"]'); if (el) el.addEventListener('keydown', function(event) { if(event.key==='Enter')confirmSavePreset(); }); }
    { const el = document.querySelector('[data-ev="ev-64"]'); if (el) el.addEventListener('click', function(event) { closeModals(); }); }
    { const el = document.querySelector('[data-ev="ev-65"]'); if (el) el.addEventListener('click', function(event) { confirmSavePreset(); }); }
    { const el = document.querySelector('[data-ev="ev-66"]'); if (el) el.addEventListener('click', function(event) { disableFanHelper(); }); }
    { const el = document.querySelector('[data-ev="ev-67"]'); if (el) el.addEventListener('click', function(event) { restoreOllamaBackup(); }); }
    { const el = document.querySelector('[data-ev="ev-68"]'); if (el) el.addEventListener('click', function(event) { openFanPermModal(); }); }
    { const el = document.querySelector('[data-ev="ev-69"]'); if (el) el.addEventListener('change', function(event) { const b = document.getElementById('btnAllowHelper'); if (b) b.disabled = !this.checked; }); }
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', bindAll);
  } else {
    bindAll();
  }
})();
