# EXIS — Apple Silicon İçin Sıfır-Root Yerel Yapay Zeka, Bellek ve Temizlik Kokpiti

**Apple Silicon Mac'lerde gerçek boş belleği, yerel yapay zeka modellerini ve güvenli disk temizliğini tek pencerede sunan %100 çevrimdışı macOS uygulaması.**

[![Son Sürüm](https://img.shields.io/github/v/release/mduhanfindikci/exis?label=S%C3%BCr%C3%BCm)](https://github.com/mduhanfindikci/exis/releases/latest)
[![Lisans: MIT](https://img.shields.io/badge/Lisans-MIT-blue.svg)](LICENSE)
[![Platform: Apple Silicon](https://img.shields.io/badge/Platform-macOS%2013.0%2B%20Yaln%C4%B1zca%20Apple%20Silicon-black.svg)](docs/COMPATIBILITY.md)
[![Gizlilik: %100 Çevrimdışı](https://img.shields.io/badge/Gizlilik-%25100%20%C3%87evrimd%C4%B1%C5%9F%C4%B1-green.svg)](PRIVACY.md)

**[Read in English → `README.md`](README.md)** · **[Dokümantasyon Dizini → `docs/README.md`](docs/README.md)** · **[Sürüm Geçmişi → `CHANGELOG.md`](CHANGELOG.md)**

---

## Neden EXIS?

Apple Silicon Mac'lerde yerel LLM'ler ve geliştirici araçlarıyla çalışırken standart araçların tek başına çözemediği üç temel sorun vardır:

1. **Gerçek Birleşik Bellek ve Grafik Bütçesi:** EXIS, doğrudan macOS Mach `host_statistics64` arayüzünü Etkinlik Monitörü formülüyle ve Metal `recommendedMaxWorkingSetSize` bütçesiyle birlikte okur; bir modeli açmadan önce gerçekten kaç GB boş yerin olduğunu 3 saniyede görürsün.
2. **Tek Listede Yerel Yapay Zeka Modelleri ve Bellek Uyumu:** Ollama, LM Studio, Hugging Face/MLX ve yerel GGUF klasörlerine dağılmış modelleri tek ekranda toplar; gerçek disk yollarını (`Sembolik Bağ → Hedef`) gösterir, modelin belleğe sığıp sığmayacağını hesaplar ve silerken başka modellerin ortak dosyalarını (`ref_count > 1`) korur.
3. **Güvenli, Sıfır-Root Temizlik ve Geri Alınabilirlik:** Xcode, Homebrew, Cargo, npm/pnpm, pip/uv, tarayıcı/editör önbelleklerini, 500 MB+ büyük dosyaları ve uygulama artıklarını `PathGuard` doğrulamasıyla yalnızca **macOS Çöp Sepeti'ne** taşır; EXIS'in yaptığı her Ollama veya başlangıç öğesi ayarını tek tıkla geri alabilirsin.

---

## Kurulum (v2.6.1)

> **Sistem Gereksinimleri:** **macOS 13.0 (Ventura) veya üzeri**, yalnızca **Apple Silicon (`arm64` — M1, M2, M3, M4, M5+)**.
>
> **Intel (`x86_64`) Mac'ler desteklenmez.**

### Seçenek 1 — Homebrew Cask (Önerilen)

```bash
brew tap mduhanfindikci/tap
brew install --cask exis
```

Güncellemek için:

```bash
brew update && brew upgrade --cask exis
```

### Seçenek 2 — Doğrudan İndirme (GitHub Releases)

En güncel Apple Silicon disk kalıbını **[GitHub Releases (`v2.6.1`)](https://github.com/mduhanfindikci/exis/releases/latest)** sayfasından (`EXIS-v2.6.1-AppleSilicon.dmg`) indirip **EXIS.app** uygulamasını **Uygulamalar** klasörüne sürükle.

Bütünlük ve SLSA derleme doğrulaması:

```bash
shasum -a 256 -c SHA256SUMS.txt
gh attestation verify EXIS-v2.6.1-AppleSilicon.dmg --repo mduhanfindikci/exis
```

> **İmzalama ve Gatekeeper Notu:** Mevcut sürümler yerel ad-hoc imzalıdır (henüz Apple Developer ID notarization yoktur). İlk açılışta macOS Gatekeeper uyarısı çıkarsa SHA-256 doğrulamasının ardından şu komutu çalıştırabilirsin:
> ```bash
> xattr -dr com.apple.quarantine /Applications/EXIS.app
> ```

### Seçenek 3 — Kaynaktan Derleme

```bash
git clone https://github.com/mduhanfindikci/exis.git
cd exis
./scripts/verify.sh   # Sürüm tutarlılığı + rustfmt + clippy (-D warnings) + 112 test
./build-exis.sh       # EXIS.app ve DMG paketini yerel dist/ klasörüne derler
```

---

## Ekran Görüntüleri ve Demo

Gerçek Apple Silicon ekran görüntüleri ve kısa tanıtım medyaları için rehber [`assets/screenshots/README.md`](assets/screenshots/README.md) içindedir.

---

## v2.6.1 ile Çalışan Özellikler (6 Sıfır-Root Yan Menü Bölümü)

EXIS, **macOS Sistem Ayarları** yan menü düzeniyle, **Türkçe ve İngilizce**, Açık/Koyu tema, klavye kısayolları (`⌘1`–`⌘6`, `⌘,`, `⌘R`, `⌘W`) ve VoiceOver/ARIA desteğiyle gelir:

1. **Genel Bakış:** 3'lü üst özet kartı (`Bellek`, `Sıcaklık`, `Depolama`), 60 saniyelik saf Rust SVG grafikler, Mach `host_statistics64` bellek + Metal GPU bütçesi, MacBook Pil Sağlığı (masaüstü Mac'lerde sahte `0%` üretmeden gizlenir), açık modeller, en çok bellek kullanan uygulamalar ve aşağı açılır sıcaklık sensörleri.
2. **Modeller:** Ollama, LM Studio, MLX / Hugging Face, llama.cpp / Jan / GPT4All / KoboldCpp ve yerel OpenAI modellerinin birleşik listesi. Aşağı açılır **Dosya Konumu** ve **Bellek Uyumu / GGUF Q4 ↔ Apple MLX 4-bit Hesaplayıcı** akordionları; `PathGuard` + `ref_count` korumalı güvenli/kalıcı silme.
3. **Temizlik:** Geliştirici ve uygulama önbellekleri (Xcode, Homebrew, Cargo, npm/pnpm/Yarn, pip/uv, geçici AI önbellekleri, Chrome/VS Code/Cursor), **Büyük Dosyalar (500 MB+)**, **Uygulama Artıkları** ve kullanıcı AI modellerini koruyan **EXIS'i Tamamen Kaldır** aracı — tümü yalnızca **macOS Çöp Sepeti'ne** taşır.
4. **Yapay Zeka:** 5 hazır hız ve bellek profili, aşağı açılır **Gelişmiş Ollama Ayarları ve Servis Kontrolü** ile özel istem yazıp canlı yanıt ve Önce → Sonra `tok/sn` / TTFT / swap farkını ölçen **Canlı Hız ve Yanıt Testi (`exis-bench`)**.
5. **Sistem:** Genel ve Menü Çubuğu tercihleri, tüm EXIS değişikliklerinin toplandığı **Yedekler ve Geri Alma (`journal.jsonl`)** ve güvenli **Başlangıç Öğeleri (`~/Library/LaunchAgents`)** yöneticisi.
6. **Tanı:** `127.0.0.1` yerel bağlantı noktası taraması, Etkinlik Monitörü kısayolu ve kopyalanabilir teknik rapor.

---

## Mimari, Güvenlik ve Dokümantasyon

- **Kod tabanı:** Modüler Cargo Workspace (**%92,4 Rust** — `19.674 / 21.299` satır), katı CSP, sıfır üretim `.unwrap()`/`.expect()` ve yalnızca `127.0.0.1` yerel ağ erişimi.
- **Belgeler:** [`docs/README.md`](docs/README.md), [`docs/COMPATIBILITY.md`](docs/COMPATIBILITY.md), [`docs/SPEC.md`](docs/SPEC.md), [`docs/UNINSTALL.md`](docs/UNINSTALL.md), [`PRIVACY.md`](PRIVACY.md), [`TERMS.md`](TERMS.md), [`SECURITY.md`](SECURITY.md), [`CONTRIBUTING.md`](CONTRIBUTING.md).
- **Lisans:** MIT License ([`LICENSE`](LICENSE), [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md)).
