# Gizlilik Politikası & KVKK Aydınlatma Metni / Privacy Policy

**Son Güncelleme / Last Updated:** 2026-12-23  
**Uygulama / Application:** EXIS (`com.mduhanfindikci.exis`)

---

## Türkçe (6698 Sayılı KVKK Kapsamında Aydınlatma)

EXIS, tamamen yerel çalışan (**Zero-Telemetry / Sıfır Telemetri**) açık kaynaklı bir macOS masaüstü uygulamasıdır. Hiçbir kişisel veriyi geliştirici sunucularına veya üçüncü taraflara aktarmaz.

### 1. Uygulamanın Yerel Olarak Okuduğu Veriler
EXIS, yalnızca arayüzde göstermek ve kullanıcının açıkça başlattığı yerel işlemleri yürütmek amacıyla **cihaz içinde (RAM üzerinde)** şu teknik verileri okur:
- **Donanım ve sistem metrikleri:** Birleşik bellek (RAM/Swap), CPU kullanımı, GPU kullanımı/belleği (`ioreg`), kök disk (`/`) kapasitesi, AppleSMC ve IOKit sıcaklık/fan sensör değerleri, macOS sürümü ve model kimliği.
- **Çalışan uygulama listesi:** Çalışan süreç adları, bellek tüketimi, uygulama paketi `CFBundleIdentifier` bilgisi ve yerel AI süreç komut satırı eşleşmeleri (`mlx_lm`, `comfyui`).
- **Yerel AI servisleri (`127.0.0.1` loopback):** Yalnızca yerel makinedeki açık AI portları (`11434`, `1234`, `8080`, `8000`, `8188`, `3000`), yüklü/kurulu Ollama model adları ve boyutları ile Ollama ortam değişkenleri (`launchctl` / kullanıcı `LaunchAgent` plist'i).

### 2. Verilerin Saklandığı Yerler
Tüm kalıcı veriler yalnızca kullanıcının kendi Mac'inde saklanır:
- **Uygulama ayarları:** `~/.config/exis/config.json` (Unix `0600` yalnızca sahip okur/yazar).
- **Tema tercihi:** WebView yerel deposu (`localStorage`, yalnızca `exis_theme` anahtarı).
- **Oturum başlangıcı (isteğe bağlı, kullanıcı açarsa):** `~/Library/LaunchAgents/com.mduhanfindikci.exis.plist`.
- **Ollama ortam ayarları (isteğe bağlı, kullanıcı kaydederse):** Kullanıcının yerel `launchctl` ortamı ve mevcut kullanıcı Ollama `LaunchAgent` plist dosyası.

### 3. Asla Toplanmayan ve Gönderilmeyen Veriler
- İnternete veya herhangi bir uzak sunucuya **sıfır ağ isteği** yapılır (yalnızca `127.0.0.1` loopback sorgulanır).
- Analitik, telemetri, çökme raporu (crash dump), cihaz kimliği (UUID/seri numarası), IP adresi veya kullanım istatistiği **toplanmaz ve gönderilmez**.
- Yerel AI sohbet içerikleri, istemler (prompt), model yanıtları, tarayıcı geçmişi veya kişisel belgeler **okunmaz**.
- Kullanıcı "Ayrıntılı Raporu Kopyala" düğmesine açıkça basmadıkça hiçbir sistem raporu panoya kopyalanmaz.

### 4. Verilerin Silinmesi ve Temiz Kaldırma
Kullanıcı, `./scripts/uninstall-exis.sh` betiğiyle veya `~/.config/exis` dizinini ve isteğe bağlı `~/Library/LaunchAgents/com.mduhanfindikci.exis.plist` dosyasını silerek uygulama tarafından oluşturulan tüm yerel verileri anında ve kalıcı olarak kaldırabilir.

---

## English

EXIS is a local-only, **zero-telemetry** open-source macOS application. It transmits zero personal or technical data to the maintainer or any third party.

### 1. What EXIS Reads Locally (In-Memory Only)
- **Hardware & system telemetry:** Unified memory, swap, CPU usage, Apple Silicon GPU stats (`ioreg`), root disk (`/`) capacity, read-only AppleSMC/IOKit temperature & fan sensors, macOS version, and Mac model ID.
- **Process metadata:** Running process names, memory footprints, `.app` `CFBundleIdentifier` values, and local AI process arguments (`mlx_lm`, `comfyui`).
- **Local AI services (`127.0.0.1` only):** Loopback TCP/HTTP health checks (`11434`, `1234`, `8080`, `8000`, `8188`, `3000`), Ollama model names/sizes, and user-level Ollama environment variables.

### 2. Where Settings Are Stored
- `~/.config/exis/config.json` (Unix permissions `0600`).
- WebView `localStorage` (`exis_theme` only).
- Optional LaunchAgent plist (only when enabled by user): `~/Library/LaunchAgents/com.mduhanfindikci.exis.plist`.

### 3. What Is Never Collected or Transmitted
- Zero outbound internet connections, zero analytics, zero telemetry, zero remote crash reporting, and zero hardware serial/UUID collection.
- Zero access to AI prompts, chats, model outputs, or personal user files.
- Diagnostic reports are only placed on the clipboard when you explicitly click **Copy Full Report**.

### 4. Deletion & Clean Uninstall
Run `./scripts/uninstall-exis.sh` or delete `/Applications/EXIS.app`, `~/.config/exis`, and `~/Library/LaunchAgents/com.mduhanfindikci.exis.plist` to remove all local application data completely.
