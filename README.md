# Kota

AI hizmetlerinin kullanım limitlerini GNOME üst panelinde gösterir: orijinal
logolarla yüzde, halka göstergeler, sıfırlanma ve "bu hızla dolar" tahmini,
maliyet tahmini (seçilen para biriminde), spline + alan grafiği, hesaplar arası
geçiş ve çalışan AI ajanları (proje, bellek, portlar, durdur).

<p align="center">
  <img src="docs/screenshots/menu.png" width="420" alt="Kota açılır penceresi: özet kutucukları, AI kullanımı halkaları, Claude ayrıntısı (ilerleme çizgileri, haftalık pay, token/maliyet/hız/model kutucukları), son 24 saat spline + alan grafiği, çalışan ajanlar">
</p>

## Ekran görüntüleri

| Limit görünümü: kutucuklar | Sekmeli düzen |
| --- | --- |
| <img src="docs/screenshots/menu-kutucuk.png" width="400" alt="5 saatlik, haftalık ve haftalık pay özet kutucukları biçiminde"> | <img src="docs/screenshots/menu-sekmeler.png" width="400" alt="Üstte sağlayıcı sekmeleri, seçili sağlayıcının ayrıntısı (açık tema)"> |
| **Son 24 saat: saatlik alan + biriken toplam** | **30 gün: günlük token + maliyet** |
| <img src="docs/screenshots/grafik-24s.png" width="400" alt="Saatlik token alanı ve gün içinde biriken toplam spline'ı, iki ölçek"> | <img src="docs/screenshots/grafik-30g.png" width="400" alt="Günlük token alanı ve günlük maliyet spline'ı (açık tema)"> |

| Sağlayıcılar ve hesaplar | Yerleşim |
| --- | --- |
| <img src="docs/screenshots/ayarlar-saglayicilar.png" width="400" alt="Sağlayıcılar ve hesap profilleri"> | <img src="docs/screenshots/ayarlar-yerlesim.png" width="400" alt="Üst panel, Hızlı Ayarlar ve tarih penceresi yerleşimi"> |
| **Görünüm** | **Bildirimler** |
| <img src="docs/screenshots/ayarlar-gorunum.png" width="400" alt="Panel biçimi, pencere harfleri, tema, çubuk renkleri"> | <img src="docs/screenshots/ayarlar-bildirimler.png" width="400" alt="Eşik, sıfırlanma, oturum ve tükenme bildirimleri"> |
| **Servis** | |
| <img src="docs/screenshots/ayarlar-servis.png" width="400" alt="Yenileme aralığı, token yenileme, yerel loglar, dil ve kısayol"> | |

## Desteklenen sağlayıcılar

| Sağlayıcı | Giriş | Gösterilen |
| --- | --- | --- |
| Claude, Codex | CLI girişi (otomatik bulunur) | plan limitleri (%) |
| Gemini | Gemini CLI Google girişi ("Bağlan" `gemini`i açar) | model başına günlük kota (%) |
| Antigravity | `agy` kuruluysa kendiliğinden bağlanır | plan, model başına kota (%), kredi |
| GitHub Copilot | GitHub token veya Copilot eklenti girişi | premium istekler (%) |
| Z.ai (GLM Coding Plan) | API anahtarı | 5 saatlik / aylık limit (%) |
| OpenRouter, DeepSeek, Kimi, SiliconFlow | API anahtarı | bakiye |
| OpenAI API, Anthropic API | yönetici anahtarı | bu ayki harcama (+ bütçe %) |

**Nerede görünür** (Ayarlar → Yerleşim; her biri ayrı açılır/kapanır):

- **Üst panel**: logo + yüzde (sol/orta/sağ ve sıra seçilebilir); tıklayınca ana pencere.
  Birden fazla limit varsa dile göre baş harfle hepsi: `G %14 · H %22` (TR: Gün/Hafta/Ay,
  EN: D/W/M). Görünüm → Üst panel → Pencereler.
- **Hızlı Ayarlar**: tek "Kota" kutucuğu (tıklama takibi duraklatır, ok ayrıntıları açar)
  veya sağlayıcı başına kutucuk; istenirse pil/Wi-Fi simgelerinin yanında logo + yüzde.
- **Tarih ve bildirim penceresi**: saate tıklayınca açılan pencerede kullanım kartı
  (sağ sütun üst/alt, sol sütun üst/alt).

**Canlı** bölümü klasör → alt proje → ajan ağacıdır: bir klasörde (ör. `~/YAZILIM`)
birden fazla proje varsa ajanın üzerinde çalıştığı proje, alt süreçlerin dizinlerinden
ve Claude Code oturum dökümündeki dosya yollarından bulunur.

**Diğer özellikler**

- **Kullanım geçmişi**: 24 saat / 7 gün / 30 gün grafiği ve "geçen haftadan %X fazla" karşılaştırması.
- **Maliyet tahmini (API eşdeğeri)**: yerel loglardaki token'lar model başına API liste
  fiyatıyla çarpılır: bugün, bu oturum, gün başına ve son 30 gün. Abonelikte bu tutarı
  ödemezsiniz; "aynı işi API ile yapsaydın" tahminidir. Fiyatı bilinmeyen modeller
  uydurulmaz, maliyete katılmaz ve "X token fiyatsız modelde" diye ayrıca gösterilir;
  `config.toml`'da `[pricing."model-öneki"]` ile eklenebilir.
- **Harcama hızı**: son 15 dakikanın ortalaması (token/dk ve ~$/sa).
- **Limit geçmişi**: her pencerenin son 30 günlük yüzde eğrisi (3 saatlik dilimler).
- **Hizmet durumu**: Claude, OpenAI ve GitHub durum sayfalarında kesinti varsa kartta uyarı,
  "Durum sayfası" düğmesi ve bildirim (kimlik bilgisi gönderilmez; `service_status = false` kapatır).
- **Düzen**: kartlar (tüm sağlayıcılar) ya da sekmeler (üstte sağlayıcı sekmeleri, seçili
  sağlayıcının ayrıntısı; Görünüm → Menü → Düzen).
- **Limit görünümü**: 5 saatlik, haftalık ve haftalık pay bölümü ilerleme çizgileri (varsayılan)
  ya da özet kutucukları gibi kutucuklar (Görünüm → Menü → Limit görünümü).
- **İstatistik kutucukları**: sağlayıcı ayrıntısında token (bu oturumun payıyla), maliyet,
  harcama hızı (son 12 saatin küçük grafiği) ve model dağılımı.
- **Ajan başına token**: her Claude Code / Codex oturumunun harcadığı token.
- **Tükenme uyarısı**: bu hızla limit, yenilenmeden önce bitecekse (varsayılan 60 dk önce) bildirim.
- **Hesap profilleri (tüm sağlayıcılar)**: Claude, Codex, Gemini, Antigravity, Copilot ve API
  anahtarlı sağlayıcılarda birden fazla hesap arasında geçiş (Ayarlar → Sağlayıcılar → Hesaplar,
  açılır penceredeki "Hesap" satırı ya da `kota account save|use|list`). Kimlik bilgileri GNOME
  Anahtarlığı'nda; geçişte etkin hesabın güncel token'ları önce geri kaydedilir.
- **Antigravity**: `agy` (Antigravity CLI) kuruluysa ayrıca bağlanmak gerekmez. Kota, çalışan bir
  Antigravity sunucusu varsa onu okur; yoksa en fazla 15 dakikada bir, kendi boş veri dizinini
  kullanan kısa ömürlü bir `agy` hub'ı başlatır (MCP sunucularınız ve eklentileriniz yüklenmez),
  kotayı okuyup kapatır. Ayarlardan kapatılırsa bir daha başlatılmaz.
- **Para birimi**: maliyet tahminleri TL, Euro, riyal, dinar ve diğer 30 para biriminde gösterilebilir
  (Ayarlar → Servis → Para birimi; günlük kur: open.er-api.com).
- **Yenilenme süresi**: özet kutucuğunda canlı geri sayım ("2 sa 47 dk", son saatte dakika ve saniye);
  istenirse yuvarlanmış (1 sa 56 dk → 2 sa).
- **Spline + alan grafiği**: son 24 saatte saatlik token alanı ve gün içinde biriken toplam
  (kendi ölçeğinde); 7 / 30 günde günlük token alanı ve günlük maliyet. Kılavuz çizgileri, iki
  yanda ölçek değerleri, üzerine gelince değer.
- **Daraltılabilir bölümler**: AI kullanımı, etkinlik, canlı ajanlar ve istatistikler başlığa
  tıklayınca katlanır; durum hatırlanır.
- **Limite duyarlı renkler**: çubuk ve halkalar doldukça yeşil → sarı → turuncu → kırmızı.
- **Panel simgesi**: AI logosu, Kota logosu ya da Kota + AI logoları. Biçim olarak
  "iki çubuklu gösterge" de seçilebilir: yazısız, üstte oturum, altta haftalık limit.
- **Açık / koyu tema** (sistemi izler), ayarlarda arama.

İlerleme çizgileri tempo işaretli: işaret, pencerenin geçen süresine göre eşit hızla
kullanılsaydı nerede olunacağını gösterir. Arka plan **Blur My Shell** ile uyumludur:
BMS açılır pencere bulanıklığı açıksa Kota yarı saydamlaşır ve BMS'in köşe
yarıçapını kullanır (Ayarlar → Görünüm → Arka plan). Bulanıklık kapalıysa ya da güç
tasarrufunda durduysa zemin GNOME'un varsayılan menü rengidir, opak.

Sağlayıcılar **Ayarlar → Sağlayıcılar**'dan açılır; anahtarlar GNOME
Anahtarlığı'nda saklanır. Hangi sağlayıcının ve hangi pencerenin (5 saat,
haftalık, model…) panelde görüneceği yine oradan seçilir.

```
Claude · Pro  ● bağlı · 23:56
  5 saatlik oturum  ███░░░░░░░░░░░░░░░░░    %14  sıfırlanma yarın 04:50 · 4 sa 54 dk sonra
  Haftalık          █▋░░░░░░░░░░░░░░░░░░     %8  sıfırlanma 13 Kas 08:00 · 6 g 8 sa sonra
  haftalık pay: Claude Code %87 · Cowork %13
  yerel log: bugün 18,9M token · bu oturumda 2,2M

Codex · Free  ● bağlı · 23:56
  30 günlük         ████████████████████   %100  sıfırlanma 3 Ara 23:11 · 26 g 23 sa sonra
```

## Mimari

```
 Claude API ─┐                         ┌─ GNOME eklentisi (panel + menü)
 Codex API  ─┤   kota daemon           │
 ~/.claude   ├─► (kota-core, Rust) ──D-Bus─┤
 ~/.codex    ┘   io.github.ensignalp.Kota  ├─ kota / kota --json
                                       └─ kota --waybar
```

- `crates/kota-core`: platformdan bağımsız çekirdek (D-Bus/GNOME bağımlılığı yok,
  ileride macOS'a taşınabilir). Sağlayıcı eklemek: `src/providers/` altına bir
  modül + `providers::build` içine bir satır.
- `crates/kota`: CLI ve D-Bus servisi (tek binary).
- `crates/kota-win`: Windows uygulaması (Tauri; görev çubuğu simgesi + açılır pencere).
  Çekirdek, hesaplar, alt proje tespiti ve TR/EN metinleri Linux sürümüyle ortaktır.
- `gnome-extension/kota@ensignalp`: GNOME 48–51 eklentisi. **Binary içermez**;
  yalnızca servisi dinler (extensions.gnome.org kuralı).

## Kurulum

Kota her Linux dağıtımında çalışır: servis **statik** bir ikilidir (glibc/OpenSSL
bağımlılığı yok, x86_64 ve aarch64), eklenti GNOME Shell 48–51 ister. GNOME
kullanmıyorsanız CLI ve Waybar modülü yine çalışır.

> **Fedora 45 / GNOME 51:** Eklenti "uyumsuz" ya da "OUT OF DATE" görünüyorsa
> **0.7.1 veya üstünü** kurun (aşağıdaki tek komut en yeni sürümü kurar), sonra oturumu
> kapatıp açın. GNOME 51 desteği 0.7.1 ile geldi.

**Tek komut (her dağıtım, sudo gerekmez):**

```sh
curl -fsSL https://raw.githubusercontent.com/ensignalp/kota/main/install.sh | sh
```

`~/.local/bin/kota`, D-Bus etkinleştirme dosyası, systemd kullanıcı birimi (systemd
varsa; yoksa servis D-Bus ile kendiliğinden başlar) ve GNOME eklentisini kurar.
Kaldırmak: `… | sh -s -- --uninstall`.

**Paketler** ([Sürümler](https://github.com/ensignalp/kota/releases)):

| Dağıtım | Komut |
| --- | --- |
| Debian, Ubuntu, Mint, Pop!_OS, Zorin, elementary | `sudo apt install ./kota_<sürüm>_amd64.deb` |
| Fedora, RHEL, openSUSE | `sudo dnf install ./kota-<sürüm>-1.*.rpm ./gnome-shell-extension-kota-*.rpm` |
| Arch, Manjaro, EndeavourOS | `packaging/arch/PKGBUILD` ile `makepkg -si` |
| Diğer (Alpine, Void, Gentoo, NixOS…) | `kota-<sürüm>-<mimari>-linux.tar.gz` içinden `./install.sh` |

Paketle kurduktan sonra: `systemctl --user enable --now kota`, ardından oturumu
kapatıp açın (Wayland'da yeni eklenti ancak böyle görünür).

İsteğe bağlı: API anahtarlarını GNOME Anahtarlığı'nda saklamak için `secret-tool`
(`libsecret-tools` / `libsecret`). Claude, Codex, Gemini ve Copilot girişleri bunsuz da çalışır.

**Kaynaktan** (Rust gerekir): `make install` · `make uninstall`

### Windows 10 / 11

Aynı tasarım ve özellikler; GNOME paneli yerine **görev çubuğu** (saatin yanındaki
sistem tepsisi). [Sürümler](https://github.com/ensignalp/kota/releases) sayfasından
`Kota_<sürüm>_x64-setup.exe` dosyasını indirip kurun (yönetici izni gerekmez).

- Simge: en dolu limitin halkası (limite duyarlı renk) + AI veya Kota logosu; üzerine
  gelince tüm değerler (`Claude  G %25 · H %24`). Tıklayınca açılır pencere, sağ tık menü.
- Açılır pencere Windows 11'in **acrylic** bulanıklığını kullanır; açık/koyu tema sistemi izler.
- Anahtarlar ve hesap profilleri **Windows Kimlik Bilgisi Yöneticisi**'nde saklanır.
- Claude Code, Codex ve Gemini CLI'ın Windows giriş dosyaları (`%USERPROFILE%\.claude` …)
  kendiliğinden bulunur. Ayarlar: `%APPDATA%\kota\`.
- Simge görünmüyorsa: Görev çubuğu ayarları → Diğer sistem tepsisi simgeleri → Kota.

Kaynaktan: `cd crates/kota-win && cargo tauri build` (Windows'ta) ya da Linux'tan
`cargo xwin` ile çapraz derleme (bkz. `docs/YAYIN.md`).

## Kullanım

```sh
kota                  # özet (servis çalışıyorsa ondan, yoksa doğrudan)
kota --json           # eklentiyle aynı JSON şeması
kota --waybar         # Waybar custom modülü (return-type: json)
kota --waybar --watch # her güncellemede bir satır (Waybar'da interval gerekmez)
kota statusline       # tek satır: Claude Code durum satırı / istem
kota tray             # KDE / XFCE / Cinnamon / MATE tepsi simgesi
kota --refresh        # şimdi yeniden sorgula
kota connect claude   # giriş için terminal aç (claude auth login / codex login)
kota providers        # desteklenen sağlayıcılar (● açık, 🔑 anahtar kayıtlı)
kota enable deepseek  # / kota disable codex
kota key set deepseek # anahtarı GNOME Anahtarlığı'na kaydet (stdin'den)
kota budget openai 50 # aylık bütçe → yüzde
kota pause | resume   # düzenli sorguyu duraklat
kota agents           # çalışan AI ajanları
kota account save claude        # etkin hesabı profil olarak kaydet (ad: e-posta)
kota account use claude is      # profile geç · kota account list
kota config --example # yorumlu örnek yapılandırma
systemctl --user status kota
journalctl --user -u kota -f
```

Yapılandırma: `~/.config/kota/config.toml` (bkz. `config.example.toml`):
sorgu aralığı (varsayılan 120 sn), eşikler (%80 / %90), sağlayıcı aç/kapa,
Claude token yenileme, yerel log taraması.

### Claude Code durum satırı

`~/.claude/settings.json`:

```json
{ "statusLine": { "type": "command", "command": "kota statusline" } }
```

Çıktı: `Opus 5.5 │ 5s %80 (2 sa 22 dk) │ Hft %60 │ ~$30,49 bugün │ 880K/dk`
(renkler limite göre; kesintide `⚠ kesinti: …`). Servisin önbellek dosyasını okur,
birkaç milisaniyede biter. `--provider codex` ile başka sağlayıcı, `--no-color` ile renksiz.

### Waybar

```jsonc
"custom/kota": {
  "exec": "kota --waybar --watch",
  "return-type": "json",
  "on-click": "kota --refresh >/dev/null"
}
```

Sınıflar: `normal`, `warning`, `critical`, `problem`. İpucu maliyeti, hızı ve kesintileri de içerir.

### Tepsi simgesi (GNOME dışı masaüstleri)

`kota tray` StatusNotifierItem simgesi açar: iki çubuklu gösterge (en dolu
sağlayıcının oturum ve haftalık limiti), ipucunda ve menüde tüm sağlayıcılar, 30 günlük
toplam, Şimdi yenile, Duraklat, ayar dosyası. Oturum açılışında başlatmak için:
`make install-tray` (`~/.config/autostart/kota-tray.desktop`). GNOME'da Kota eklentisi
daha zengindir; tepsi simgesi AppIndicator eklentisiyle de çalışır. Tepsisiz derlemek için
`cargo build --no-default-features`.

Eklenti ayarları (Uzantılar → Kota): panel konumu, "her sağlayıcı / en yüksek",
kalan yüzde, panelde gizlenen sağlayıcılar, eşik bildirimleri, dil (TR/EN).

## Giriş

- **Sıfır giriş:** Claude Code / Codex zaten girişliyse Kota onların giriş
  dosyalarını (`~/.claude/.credentials.json`, `~/.codex/auth.json`) bulur.
- **Bağlı değilse:** menüdeki "Bağlan" düğmesi terminalde sağlayıcının kendi giriş
  komutunu açar. Servis dosyayı izler (5 sn) ve bağlantıyı kendiliğinden algılar.
- **Oturum süresi dolunca:** kart "Yeniden bağlan" gösterir, son bilinen değerler
  "eski veri" olarak kalır; sıfırlanma zamanı geçen pencere ~%0 olarak tahmin edilir.

## Gizlilik ve güvenlik

- Token'lar **hiçbir zaman loglanmaz, önbelleğe yazılmaz, başka yere gönderilmez.**
  Yalnızca sağlayıcının kendi API'sine (`api.anthropic.com`,
  `platform.claude.com`, `chatgpt.com`) gider.
- `~/.cache/kota/snapshot.json` yalnızca yüzdeleri ve zamanları içerir.
- Eklenti token görmez; veriyi D-Bus üzerinden JSON olarak alır.
- **Claude token yenileme:** erişim token'ı 8 saatte bir dolar. Kota, Claude
  Code'un kendi kilit protokolünü (`~/.claude/.oauth_refresh.lock` + eski kilit,
  kilit altında yeniden okuma, compare-and-swap yazma) birebir izleyerek yeniler
  ve dosyaya geri yazar; böylece Claude Code oturumu bozulmaz. Kapatmak için
  `[claude] refresh_tokens = false`. Ayrıntı: `docs/kesif.md`.
- Codex token'ı yenilenmez (10 gün geçerli, Codex kendisi yeniler).

## Uyarı

Kullanılan endpoint'ler **belgelenmemiştir** ve haber vermeden değişebilir.
Ayrıştırma toleranslıdır (bilinmeyen alanlar yok sayılır, yeni pencere türleri
otomatik gösterilir); API bozulursa yerel loglara ve son bilinen değere düşülür.

## Geliştirme

```sh
make test          # gerçek yanıt fixture'ları, sahte HTTP sunucusuyla token yenileme/kilit/CAS
cargo clippy --all-targets
make pack          # extensions.gnome.org için zip (dist/)
make rpm           # Fedora RPM (packaging/rpm/kota.spec) · yayın: docs/YAYIN.md
```

## Yol haritası

Bitti: keşif, MVP, 11 sağlayıcı, libsecret anahtarları, ayarlardan sağlayıcı
ekleme, panel seçimi (sağlayıcı + pencere), logo/halka/yazı panel biçimleri,
tükenme tahmini, son 24 saat grafiği, çalışan ajanlar (durdur, klasör, portlar),
eşik/sıfırlanma/oturum bildirimleri, duraklatma, klavye kısayolu, TR/EN, Waybar.

Bitti (0.5): kullanım geçmişi, ajan başına token, hesap profilleri, tükenme uyarısı,
açık tema, RPM paketi.

Yeni (yayımlanmadı): maliyet tahmini (API eşdeğeri), harcama hızı, limit geçmişi, hizmet durumu
uyarısı, iki çubuklu panel göstergesi, sekmeli düzen, Claude Code durum satırı,
`--waybar --watch`, KDE/XFCE tepsi simgesi.

Sırada: Antigravity ve Cursor (doğrulanabilir bir kurulumla), Flatpak.

Kota logosu: `assets/logo/` (SVG + 256/512/1024 PNG; `kota-app` yuvarlak kare uygulama
simgesi, `kota-symbolic` tek renkli panel simgesi).

Sağlayıcı logoları: [Lobe Icons](https://github.com/lobehub/lobe-icons) (MIT). Marka adları ve
logolar sahiplerinindir; yalnızca hizmeti tanıtmak için kullanılır.
