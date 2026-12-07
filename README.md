# Pbattle

**Yerel, çevrimdışı bölge savaşı.** [OpenFront.io](https://github.com/openfrontio/OpenFrontIO)
kurallarının Rust ve wgpu ile yazılmış, hesap ya da sunucu istemeyen bir
yeniden yorumu. Tek başına oynanır; karşındaki ulusları yapay zekâ yönetir.

![Oyun ekranı: harita, bölgeler, HUD ve küçük harita](assets/screenshot-game.png)

> Bu depo bir kopya değil, kural uyarlamasıdır. Simülasyon sıfırdan Rust ile
> yazıldı; OpenFront'un TypeScript motorundan yalnızca sayısal kurallar ve
> davranış modelleri okunup yeniden uygulandı. Ayrıntı: [docs/MECHANICS.md](docs/MECHANICS.md).

## Özellikler

- **Çevrimdışı:** ağ, hesap, telemetri yok. Bütün oyun tek süreçte döner.
- **Deterministik simülasyon:** sabit 100 ms adım, tohumlanmış PRNG, kayıt/yükleme.
- **Tarafsız ve düşman toprağına yayılan saldırılar:** cephe öncelik kuyruğu,
  araziye göre kayıp, savunma noktası desteği.
- **Ekonomi:** altın geliri, şehir (ordu üst sınırı), savunma noktası, 15 şehir
  ve 10 savunma noktası sınırı, artan maliyetler.
- **Yapay zekâ:** uluslar genişler, zayıf komşuya saldırır, şehir ve savunma
  noktası kurar; üç zorluk seviyesi.
- **wgpu çizimi:** milyonlarca kareyi tek tam ekran geçişte, sahiplik ve arazi
  dokularından çizer; sınır, kıyı ve yükseklik gölgelemesi gölgelendiricide.
- **Arayüz:** egui ile HUD, puan tablosu, küçük harita, doğma seçimi, kayıt.
- **Yerel Linux uygulaması:** Wayland/X11, Vulkan (GL yedeği), tek ikili.

![Ana menü](assets/screenshot-menu.png)

## Durum

Bu **v0.1** dikey dilimidir: kara savaşı, genişleme, şehirler, savunma
noktaları, yapay zekâ, zafer/elenme, kayıt ve tam arayüz çalışır. Deniz
taşıtları, savaş gemileri, nükleer silahlar ve ittifaklar [yol
haritasında](ROADMAP.md).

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
./install.sh            # ~/.local/bin/pbattle + masaüstü girdisi
./install.sh --system   # /usr/local (sudo)
```

## Oynanış

Doğmak için haritada bir kara parçasına tıkla. Doğduktan sonra:

| Girdi | İşlev |
|---|---|
| Sol tık (tarafsız/düşman kare) | Seçilen oran kadar askerle saldır |
| Sol tık (inşa modu) | Şehir/savunma noktası kur |
| Sağ tık | İnşa modunu iptal et |
| Sağ tuş sürükle | Haritayı kaydır |
| Tekerlek | Yakınlaştır/uzaklaştır |
| `C` / `D` | Şehir / savunma noktası inşa modu |
| `Boşluk` | Duraklat |
| `1` `2` `3` | Oyun hızı |
| `Tab` | Puan tablosu |
| `F1` | Yardım |
| `F5` / `F9` | Kaydet / yükle |
| `F11` | Tam ekran |

Kazanmak için kara karelerinin **%80'ini** al. Şehir her seviyede ordu üst
sınırını 250.000 yükseltir ve ele geçirilebilir. Savunma noktası 30 kare
çevresinde saldırı kaybını 5 katına, ilerlemeyi 3 katına çıkarır.

Ordu üst sınırı bölge sayısıyla **ağır ağır** büyür (`2·(n^0.6·1000+50000)`),
yani sadece toprak toplamak yetmez; şehir kurmak gerekir. Asker üretimi sınıra
yaklaştıkça yavaşlar.

## Depo düzeni

| Yol | İçerik |
|---|---|
| `crates/pbattle-map` | Arazi, prosedürel üretim, OpenFront `.bin` harita okuyucu |
| `crates/pbattle-core` | Deterministik simülasyon: sahiplik, ordu, saldırı, bina |
| `crates/pbattle-ai` | Ulus/kabile davranışı |
| `crates/pbattle-render` | wgpu çizimi, kamera, küçük harita |
| `crates/pbattle-app` | winit olay döngüsü, egui arayüzü, kayıt |
| `docs/` | Mimari, kurallar, harita biçimi |

Mimari ve veri akışı: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Sınama

```bash
cargo test --workspace
cargo clippy --workspace --all-targets
```

Çekirdek testleri doğma, saldırı maliyeti, bina kuralları, elenme, zafer ve
aynı tohumun aynı durumu üretmesini kapsar.

## Lisans ve atıf

Kaynak **AGPL-3.0-or-later**. Kurallar ve oynanış
[OpenFrontIO](https://github.com/openfrontio/OpenFrontIO) projesinden
uyarlanmıştır (AGPL-3.0); harita dosyaları kullanılırsa OpenFront varlık
lisansı (CC BY-SA 4.0) geçerlidir. Ayrıntı: [CREDITS.md](CREDITS.md).

İnceleme yöntemi: [morluto/rea](https://github.com/morluto/rea) ile kaynak ve
çalışma zamanı davranışı izlenerek kurallar çıkarıldı.
