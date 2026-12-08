# Pbattle

**Yerel, çevrimdışı bölge savaşı.** [OpenFront.io](https://github.com/openfrontio/OpenFrontIO)
kurallarının Rust ve wgpu ile yazılmış, hesap ya da sunucu istemeyen bir
yeniden yorumu. Tek başına oynanır; karşındaki ulusları yapay zekâ yönetir.

![Oyun ekranı: harekât masası arayüzü, bölgeler, limanlar, savaş gemisi menzili ve küçük harita](assets/screenshot-game.png)

> Bu depo bir kopya değil, kural uyarlamasıdır. Simülasyon sıfırdan Rust ile
> yazıldı; OpenFront'un TypeScript motorundan yalnızca sayısal kurallar ve
> davranış modelleri okunup yeniden uygulandı. Ayrıntı: [docs/MECHANICS.md](docs/MECHANICS.md).

## Özellikler

- **Çevrimdışı:** ağ, hesap, telemetri yok. Bütün oyun tek süreçte döner.
- **Deterministik simülasyon:** sabit 100 ms adım, tohumlanmış PRNG, kayıt/yükleme.
- **Tarafsız ve düşman toprağına yayılan saldırılar:** cephe öncelik kuyruğu,
  araziye göre kayıp, savunma noktası desteği.
- **Arazi:** sıradağlar, karlı geçilmez zirveler ve geçitler; yokuş yukarı
  saldırı pahalı ve yavaş, yokuş aşağı ucuz.
- **Stratejik noktalar:** altın madeni (gelir), kale (çevresini tahkim eder),
  kasaba (ordu sınırı). İnşa edilmez, toprağıyla ele geçirilir.
- **Hedefli saldırı:** tıkladığın kare cephenin odağı olur, ordu oraya kama gibi
  ilerler.
- **Ekonomi:** altın geliri, şehir (ordu üst sınırı), savunma noktası, liman
  (deniz geliri ve savaş gemisi üretimi), artan maliyetler.
- **Deniz savaşı:** kıyı yumuşatmalı deniz A*'sı, taşıma gemisiyle amfibi
  çıkarma ve geri çekilme, savaş gemisi devriyesi, topçu menzili, onarım ve
  gazilik rütbeleri.
- **Yapay zekâ:** uluslar genişler, zayıf komşuya saldırır, şehir/savunma/liman
  kurar, donanma çıkarıp deniz aşırı çıkarma yapar; üç zorluk seviyesi.
- **wgpu çizimi:** milyonlarca kareyi tek tam ekran geçişte, sahiplik ve arazi
  dokularından çizer; sınır, kıyı, deniz derinliği ve gölgeleme gölgelendiricide.
- **Arayüz:** Slint ile harekât masası HUD'u, liderler tablosu, küçük harita,
  gemi seçimi/rota göstergesi, doğma seçimi, kayıt.
- **Müzik:** kodda bestelenmiş, telifsiz "Cephe Hattı" (Re minör, 84 BPM,
  ~91 sn dikişsiz döngü): yaylı ostinato, timpani, trampet marşı, fifre.
  `cargo run --release -p pbattle-audio --example music_wav -- dosya.wav` ile
  WAV olarak da yazılır.
- **Yerel Linux uygulaması:** Wayland/X11, Vulkan (GL yedeği), tek ikili.

![Ana menü ve canlı harita önizlemesi](assets/screenshot-menu.png)

## Durum

**v0.3** (arazi ve cephe) tamamlandı: sıradağlar, yükseklik avantajı,
stratejik noktalar ve hedefli saldırı. **v0.2** ile gelenler: kara savaşı, genişleme, şehirler, savunma noktaları,
limanlar, amfibi taşıma gemileri, devriye gezen savaş gemileri, yapay zekâ,
zafer/elenme, kayıt ve Slint arayüzü çalışır. Nükleer silahlar, diplomasi ve
harita paketleri [yol haritasında](ROADMAP.md).

## Derleme

Gerekenler: Rust 1.90+, Vulkan sürücüsü, Wayland veya X11 geliştirme
başlıkları.

```bash
cargo build --release -p pbattle-app
./target/release/pbattle
```

Arch Linux için:

```bash
sudo pacman -S --needed base-devel rust vulkan-icd-loader libxkbcommon wayland
```

Diğer dağıtımlarda `mesa`/satıcı Vulkan sürücüsü, `libxkbcommon`, `wayland`
ve X11 başlıkları gerekir.

### Kurulum

```bash
./install.sh            # ~/.local/bin/pbattle + masaüstü girdisi ve simge
./install.sh --system   # /usr/local (sudo)
```

### Komut satırı seçenekleri

```bash
pbattle                        # Ana menüyle başlat
pbattle --map /yol/maps/world  # OpenFront harita paketiyle başlat
pbattle --load kayit.ron       # Belirli bir kayıt dosyasını doğrudan aç
pbattle --auto                 # Hızlı başlangıç (otomatik doğma)
```

## Oynanış

Doğmak için haritada bir kara parçasına tıkla. Doğduktan sonra:

| Girdi | İşlev |
|---|---|
| Sol tık (tarafsız/düşman kare) | Komşuysa karadan (cephe tıklanan kareye yönelir), deniz aşırıysa taşıma gemisiyle saldır |
| Sol tık (gemi) | Gemiyi seç (menzil, rota, geri çekilme kartı) |
| Sol tık (inşa/donanma modu) | Şehir, savunma, liman, savaş gemisi veya deniz çıkarması |
| Sağ tık | İnşadan çık veya seçili savaş gemisinin devriye noktasını taşı |
| Sürükle | Haritayı kaydır |
| Tekerlek | Yakınlaştır/uzaklaştır |
| `Q` / `E` | Saldırı gücünü %5 azalt / artır |
| `C` / `D` / `P` | Şehir / savunma noktası / liman inşa modu |
| `W` / `T` / `R` | Savaş gemisi / deniz çıkarması / seçili taşımayı geri çek |
| `Boşluk` | Duraklat |
| `1` `2` `3` | Oyun hızı |
| `Tab` / `H` | Liderler tablosu / başlangıca odaklan |
| `F1` | Yardım |
| `F5` / `F9` | Kaydet / yükle |
| `F11` | Tam ekran |
| `M` | Müziği aç/kapat (`PBATTLE_MUTE=1` tamamen kapatır) |

Kazanmak için kara karelerinin **%80'ini** al. Şehir ordu üst sınırını
+250.000 yükseltir ve ele geçirilebilir. Savunma noktası 30 kare çevresinde
saldırı kaybını 5 katına, ilerlemeyi 3 katına çıkarır.

Denize bakan kıyılara **liman** (`P`) kurarak ek altın geliri ve **savaş
gemisi** (`W`) üretimi açabilirsin. Kara sınırı olmayan bir hedefe tıklamak
veya **deniz çıkarması** (`T`) modunu kullanmak kıyıdan/limandan taşıma gemisi
kaldırır; seçili taşıma gemisini `R` ile geri çekebilir, seçili savaş gemisinin
devriye noktasını suya sağ tıklayarak taşıyabilirsin. Savaş gemileri düşman
gemilerini batırdıkça gazilik rütbesi (`★`–`★★★`) kazanır.

Haritadaki **stratejik noktalar** toprağıyla birlikte ele geçer: altın madeni
saniyede +400 altın, kale 18 kare çevresinde saldırıları 3 kat pahalı yapar,
kasaba ordu sınırını +120.000 artırır. Dağlara **yokuş yukarı** saldırmak kayıpları
iki katına kadar çıkarır; imleç bilgisinde "Saldırırsan" satırı bunu gösterir.
Karlı zirveler geçilmez, geçitler cephenin kilit noktalarıdır.

Ordu üst sınırı bölge sayısıyla **ağır ağır** büyür (`2·(n^0.6·1000+50000)`),
yani sadece toprak toplamak yetmez; şehir kurmak gerekir. Asker üretimi sınıra
yaklaştıkça yavaşlar.

## Depo düzeni

| Yol | İçerik |
|---|---|
| `crates/pbattle-map` | Arazi, prosedürel üretim, deniz A*'sı ve bileşenler, OpenFront `.bin` okuyucu |
| `crates/pbattle-core` | Deterministik simülasyon: sahiplik, ordu, saldırı, yapı, gemi ve topçu |
| `crates/pbattle-ai` | Ulus/kabile kara ve deniz davranışı |
| `crates/pbattle-render` | wgpu harita çizimi, kamera, küçük harita |
| `crates/pbattle-app` | Slint arayüzü, olay döngüsü, gemi seçimi ve kayıt |
| `docs/` | Mimari, kurallar, harita biçimi |

Mimari ve veri akışı: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Sınama

```bash
cargo test --workspace
cargo clippy --workspace --all-targets
```

Çekirdek, harita ve yapay zekâ testleri doğma, saldırı maliyeti, bina
kuralları, deniz A*'sı ve bileşen kontrolü, amfibi çıkarma/geri çekilme, savaş
gemisi gaziliği, elenme, zafer ve aynı tohumun aynı durumu üretmesini kapsar.

## Lisans ve atıf

Kaynak **AGPL-3.0-or-later**. Kurallar ve oynanış
[OpenFrontIO](https://github.com/openfrontio/OpenFrontIO) projesinden
uyarlanmıştır (AGPL-3.0); harita dosyaları kullanılırsa OpenFront varlık
lisansı (CC BY-SA 4.0) geçerlidir. Ayrıntı: [CREDITS.md](CREDITS.md).

İnceleme yöntemi: [morluto/rea](https://github.com/morluto/rea) ile kaynak ve
çalışma zamanı davranışı izlenerek kurallar çıkarıldı.
