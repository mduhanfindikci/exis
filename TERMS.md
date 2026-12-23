# Kullanım Koşulları & Donanım Risk Bilgilendirmesi / Terms of Use

**Son Güncelleme / Last Updated:** 2026-12-23  
**Lisans / License:** [MIT License](LICENSE)

---

## Türkçe

### 1. Lisans ve "OLDUĞU GİBİ" (AS-IS) Sunum
EXIS, [MIT Lisansı](LICENSE) altında ücretsiz ve açık kaynaklı olarak **"OLDUĞU GİBİ"**, açık veya zımni hiçbir garanti (ticari elverişlilik, belirli bir amaca uygunluk veya kesintisiz çalışma garantisi dâhil) olmaksızın sunulur.

### 2. Donanım ve Fan Kontrolü Açık Risk Onayı
- EXIS'in mevcut sürümü varsayılan olarak **salt-okunur (Read-Only)** donanım izleme modunda çalışır; eski `setuid root` fan yardımcısı kurulumu güvenlik nedeniyle devre dışı bırakılmıştır.
- Gelecekte Apple Developer ID imzalı `SMAppService` + XPC mimarisiyle fan yazma kontrolü yeniden etkinleştirildiğinde veya sisteminizde daha önce kurulmuş eski bir yardımcı mevcutsa:
  - AppleSMC fan kayıtlarına yazmak, Apple tarafından belgelenmemiş düşük seviyeli donanım arayüzlerini kullanır.
  - Yanlış fan eğrileri, harici yazılım çakışmaları veya macOS güncellemeleri termal kısma (throttling), aşırı ısınma veya beklenmedik fan davranışına yol açabilir.
  - Fan hızı kontrolünü etkinleştirmek ve kullanmak tamamen **kullanıcının kendi sorumluluğundadır**.
  - Herhangi bir anormal sıcaklık veya fan davranışı gözlemlediğinizde fanları derhal **macOS Otomatik** moduna döndürmeniz ve uygulamayı/yardımcıyı kaldırmanız önerilir.

### 3. Uygulama Kapatma (Bellek Temizleme)
Bellek Temizleme özelliği, yalnızca kullanıcının onay penceresinde açıkça işaretlediği uygulamalara standart macOS `Quit` (Apple Event) sinyali gönderir. Kaydedilmemiş çalışmaların korunması için uygulamalar normal kapanma prosedürüne tabi tutulur; yine de önemli çalışmalarınızı kaydetmeniz önerilir.

### 4. Ticari Markalar
Apple, macOS, Mac ve Apple Silicon, Apple Inc.'in tescilli ticari markalarıdır. EXIS bağımsız bir açık kaynak projesidir ve Apple Inc. ile bağlantılı değildir.

---

## English

### 1. License & "AS IS" Warranty Disclaimer
EXIS is provided free and open-source under the [MIT License](LICENSE) **"AS IS"**, without warranty of any kind, express or implied, including merchantability, fitness for a particular purpose, or non-infringement.

### 2. Explicit Hardware & Fan Control Risk Acknowledgment
- The current EXIS release operates in **Read-Only** hardware telemetry mode by default; legacy `setuid root` fan helper installation is disabled for security.
- When signed `SMAppService` + XPC fan control becomes available in a future notarized release (or if you retain a legacy helper on your system):
  - Writing to AppleSMC fan registers uses undocumented low-level hardware interfaces.
  - Misconfigured fan curves, third-party tool conflicts, or macOS updates may cause thermal throttling, elevated temperatures, or unexpected acoustic/fan behavior.
  - Enabling and using manual fan control is solely **at your own risk**.
  - If you observe abnormal temperatures or fan behavior, immediately restore **macOS Automatic** fan control and uninstall any fan helper.

### 3. Background Application Quit (Clean Memory)
Clean Memory sends standard macOS `Quit` Apple Events only to applications you explicitly check and confirm in the dialog. Always save critical work before quitting applications.

### 4. Trademarks
Apple, macOS, Mac, and Apple Silicon are trademarks of Apple Inc. EXIS is an independent open-source project and is not affiliated with Apple Inc.
