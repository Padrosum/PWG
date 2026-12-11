# PWG: Padros' War Game

![PWG: Padros' War Game](assets/logo.png)

**Yerel, çevrimdışı bölge savaşı.** Eski adı Pbattle. [OpenFront.io](https://github.com/openfrontio/OpenFrontIO)
kurallarının Rust ve wgpu ile yazılmış, hesap ya da sunucu istemeyen bir
yeniden yorumu. Tek başına oynanır; karşındaki ulusları yapay zekâ yönetir.

![Oyun ekranı: kabartmalı topografik harita, müttefikin diplomasi kartı, liderler tablosu, saldırı planı ve küçük harita](assets/screenshot-game.png)

> Bu depo bir kopya değil, kural uyarlamasıdır. Simülasyon sıfırdan Rust ile
> yazıldı; OpenFront'un TypeScript motorundan yalnızca sayısal kurallar ve
> davranış modelleri okunup yeniden uygulandı.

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
- **Nehirler:** dağlardan denize araziyi izleyen akış ağı; geçmesi pahalı ve
  yavaş, nehir boyu altın getirir.
- **İkmal hattı:** düşman toprağına derinleştikçe kayıp artar; ele geçirilen
  kasaba ve kale ileri üs olur.
- **Ekonomi:** gelir kalemleri (taban, toprak, liman, maden, nehir, ticaret;
  altının üstüne gelince döküm), şehir (ordu üst sınırı), savunma noktası,
  liman (gelir, ticaret ve savaş gemisi), artan maliyetler. Limanlar başka
  ulusların limanlarına **ticaret gemisi** yollar; varan gemi iki tarafa da
  uzaklıkla artan altın getirir.
- **Diplomasi:** süreli ittifak (teklif, kabul, uzatma), müttefike altın ve asker
  bağışı, ambargo (ticareti keser, savaş gemilerin o ulusun ticaret gemilerini
  avlar), ihanet (hain damgası: savunma zayıflar, herkesin tutumu düşer).
  Uluslar birbirine bir tutumla bakar; saldırı, ticaret, bağış ve ihanet onu
  değiştirir. Yapay zekâ teklifleri buna, güç dengesine ve ortak düşmana göre
  tartar; Zor ve Acımasız uluslar zayıflayan müttefiki sırtından vurabilir.
- **Takımlar ve ortak zafer:** 2-4 sabit takım (takım arkadaşı süresiz
  müttefik, toprak birlikte sayılır); serbest oyunda sağ kalan herkes müttefikse
  oyun ortak zaferle biter. Diplomasi, takımlar, ittifak süresi ve ihanet bedeli
  yeni oyun ayarlarında.
- **Stratejik silahlar:** füze silosu, atom ve hidrojen bombası, onlarca başlığa
  bölünen MIRV; SAM rampası iniş evresindeki bombayı vurur. Patlama toprağı
  tarafsızlaştırır, yapıları yıkar, orduyu eritir ve geride saldırıyı
  pahalılaştıran serpinti bırakır. Yörünge yayı, hedef ve patlama halkaları
  haritada görünür.
- **Ses:** kodda bestelenmiş müzik ("Cephe Hattı") ve yine kodda sentezlenen
  19 efekt: saldırı emri, inşa, gemi, füze, önleme, patlama, nokta kazanma ve
  kaybetme, ittifak, ihanet, ticaret, zafer. Haritadaki olay ekranın hangi
  yanındaysa oradan, ekran dışındaysa kısık duyulur. Dinlemek için:
  `cargo run --release -p pwg-audio --example sfx_wav -- efektler.wav`.
- **Harita arşivi:** menüde `H` ya da **Arşiv**. OpenFront'un 150'yi aşkın
  gerçek dünya haritası küçük resimleriyle listelenir, tıklayınca arşive iner;
  `manifest.json` ve `map.bin` içeren bir klasör de eklenebilir. Seçilen harita
  menüde büyük önizlemeyle görünür. Ağ yalnız katalogda kullanılır.
- **Deniz savaşı:** kıyı yumuşatmalı deniz A*'sı, taşıma gemisiyle amfibi
  çıkarma ve geri çekilme, savaş gemisi devriyesi, topçu menzili, onarım ve
  gazilik rütbeleri.
- **Yapay zekâ:** uluslar genişler, zayıf komşuya saldırır, şehir/savunma/liman
  kurar, donanma çıkarıp deniz aşırı çıkarma yapar, ittifak kurar ve bozar; dört zorluk seviyesi (Kolay,
  Normal, Zor, Acımasız), her biri yalnız asker sayısını değil karar biçimini de
  değiştirir.
- **Ayarlar:** müzik ve düzeyi; kabartma, ülke rengi, eş yükselti, nehir, ızgara,
  ad ve işaret görünürlüğü, tam ekran; otomatik kayıt, başlangıç saldırı gücü;
  yeni oyun için nehir yoğunluğu, ikmal menzili, nokta sayısı, zafer eşiği.
  `~/.config/pwg/settings.ron` dosyasında saklanır.
- **Saldırı planları:** yayıl (eski), hücum (dar koridorla hedefe yüklenir, alınca
  durur) ve bölge (tıklanan çevreyi alır, durur, artan asker döner). Gereken asker
  oyunun kopyasında prova edilerek hesaplanır; fare hedefte durunca görünür.
- **Hareket:** yeni alınan kareler bir an parlar; kendi saldırıların ve sana gelen
  saldırılar cephede akan oklarla görünür; maden, kale ya da kasaba el değiştirince
  halka yayılır; kamera süzülür. Ayarlardan Kapalı, Sade ya da Tam.
- **wgpu çizimi:** milyonlarca kareyi tek tam ekran geçişte, sahiplik ve arazi
  dokularından çizer; sınır, kıyı, deniz derinliği ve gölgeleme gölgelendiricide.
- **Arayüz:** Slint ile harekât masası HUD'u, liderler tablosu, küçük harita,
  gemi seçimi/rota göstergesi, doğma seçimi, kayıt.
- **Müzik:** kodda bestelenmiş, telifsiz "Cephe Hattı" (Re minör, 84 BPM,
  ~91 sn dikişsiz döngü): yaylı ostinato, timpani, trampet marşı, fifre.
  `cargo run --release -p pwg-audio --example music_wav -- dosya.wav` ile
  WAV olarak da yazılır.
- **Yerel Linux uygulaması:** Wayland/X11, Vulkan (GL yedeği), tek ikili.

![Ana menü ve canlı harita önizlemesi](assets/screenshot-menu.png)

## Durum

Son sürüm **v1.0.1** ([sürüm notları](https://github.com/Padrosum/PWG/releases/tag/v1.0.1)):
yol haritasının bütün aşamaları tamam. Hazır paketler
[sürümler sayfasında](https://github.com/Padrosum/PWG/releases):

- **Linux:** `pwg-<sürüm>-x86_64.AppImage` (glibc 2.35+), çalıştırılabilir
  yapıp açın.
- **Windows 10/11:** `PWG-<sürüm>-windows-x86_64.zip`; açıp `PWG.exe`'yi
  çalıştırın, kurulum gerekmez. Dosya imzasız olduğundan SmartScreen uyarı
  verebilir ("Ek bilgi" > "Yine de çalıştır").

Arazi ve cephe, deniz, stratejik silahlar, diplomasi ve ekonomi, takımlar,
harita arşivi, ses, tekrar, Türkçe/İngilizce arayüz ve ekran okuyucu desteği
var.

## Derleme

Gerekenler: Rust 1.92+, Vulkan sürücüsü, Wayland veya X11 geliştirme
başlıkları.

```bash
cargo build --release -p pwg-app
./target/release/pwg
```

Arch Linux için:

```bash
sudo pacman -S --needed base-devel rust vulkan-icd-loader libxkbcommon wayland
```

Diğer dağıtımlarda `mesa`/satıcı Vulkan sürücüsü, `libxkbcommon`, `wayland`
ve X11 başlıkları gerekir.

### Kurulum

```bash
./install.sh            # ~/.local/bin/pwg + masaüstü girdisi ve simge
./install.sh --system   # /usr/local (sudo)
```

### AppImage

```bash
./packaging/appimage.sh          # podman/docker ile Debian bookworm'da derler
./packaging/appimage.sh --yerel  # kapsayıcısız, bu makinenin glibc'siyle
```

Çıktı `target/pwg-<sürüm>-x86_64.AppImage`. Kapsayıcıda derlenen paket
glibc 2.36 ve üstünü ister (Debian 12, Ubuntu 23.04+, Fedora 37+). Vulkan,
Wayland/X11, ALSA ve fontconfig sistemden gelir. Harita indirmek için `curl`
gerekir.

### Komut satırı seçenekleri

```bash
pwg                        # Ana menüyle başlat
pwg --map /yol/maps/world  # OpenFront harita paketiyle başlat
pwg --load kayit.ron       # Belirli bir kayıt dosyasını doğrudan aç
pwg --auto                 # Hızlı başlangıç (otomatik doğma)
pwg --replay tekrar.ron    # Bir tekrar dosyasını izle
```

Her oyunun tekrarı `$XDG_DATA_HOME/pwg/last-replay.ron` dosyasına yazılır
(ana menüye dönünce ya da çıkınca); menüdeki "Son oyunu izle" onu oynatır.
Kayıt alınırken tekrar da yanına yazılır, yüklenen oyun kaydı sürdürür.

## Oynanış

Doğmak için haritada bir kara parçasına tıkla. Doğduktan sonra:

| Girdi | İşlev |
|---|---|
| Sol tık (tarafsız/düşman kare) | Komşuysa karadan (cephe tıklanan kareye yönelir), deniz aşırıysa taşıma gemisiyle saldır |
| Sol tık (gemi) | Gemiyi seç (menzil, rota, geri çekilme kartı) |
| Sol tık (inşa/donanma modu) | Şehir, savunma, liman, savaş gemisi veya deniz çıkarması |
| Sağ tık | Başka ulusun toprağında: diplomasi kartı; inşadan çık; seçili savaş gemisinin devriye noktasını taşı |
| `I` | İmlecin altındaki ulusun diplomasi kartı (liderler tablosunda satıra tıklamak da açar) |
| Sürükle | Haritayı kaydır |
| Tekerlek | Yakınlaştır/uzaklaştır |
| `Q` / `E` | Saldırı gücünü %5 azalt / artır |
| `C` / `D` / `P` | Şehir / savunma noktası / liman inşa modu |
| `W` / `T` / `R` | Savaş gemisi / deniz çıkarması / seçili taşımayı geri çek |
| `S` / `A` / `N` | Füze silosu / SAM rampası / nükleer silah (yeniden basınca atom, hidrojen, MIRV, kapalı) |
| `Boşluk` | Duraklat |
| `1` `2` `3` | Oyun hızı |
| `Tab` / `H` | Liderler tablosu / başlangıca odaklan |
| `F1` | Yardım |
| `F5` / `F9` | Kaydet / yükle |
| `F11` | Tam ekran |
| `M` | Müziği aç/kapat (`PWG_MUTE=1` tamamen kapatır) |
| `O` | Ayarlar |
| `Y` `U` `B` | Saldırı planı: yayıl, hücum, bölge (`B` yeniden: bölge boyu) |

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

**Diplomasi** kartından ittifak önerir, müttefike altın ya da asker gönderir,
ambargo koyarsın. Gelen teklif ekranın üstünde 15 saniye bekler. İttifak 5
dakika sürer, son dakikasında uzatılabilir; müttefike saldırılamaz, önce
ittifakı bozmak gerekir ve bu ihanettir: 45 saniye hain sayılırsın, savunman
yarıya iner, bütün ulusların gözünde düşersin.

**Stratejik silahlar** için önce iç bölgeye **füze silosu** (`S`) kur; `N`
atom, hidrojen ve MIRV arasında geçer, hedefe tıklamak en yakın hazır silodan
fırlatır. Düşmanın silosu varsa korumak istediğin yere **SAM rampası** (`A`)
kur: 70 kare içine inen atom ve hidrojen bombalarını vurur, MIRV'i durduramaz.
Sana yönelen füzenin yayı ve hedef halkası kırmızı çizilir.

Ordu üst sınırı bölge sayısıyla **ağır ağır** büyür (`2·(n^0.6·1000+50000)`),
yani sadece toprak toplamak yetmez; şehir kurmak gerekir. Asker üretimi sınıra
yaklaştıkça yavaşlar.

## Depo düzeni

| Yol | İçerik |
|---|---|
| `crates/pwg-map` | Arazi, prosedürel üretim, deniz A*'sı ve bileşenler, OpenFront `.bin` okuyucu |
| `crates/pwg-core` | Deterministik simülasyon: sahiplik, ordu, saldırı, yapı, gemi ve topçu |
| `crates/pwg-ai` | Ulus/kabile kara, deniz ve diplomasi davranışı |
| `crates/pwg-render` | wgpu harita çizimi, kamera, küçük harita |
| `crates/pwg-app` | Slint arayüzü, olay döngüsü, gemi seçimi, kayıt ve harita arşivi |

## Sınama

```bash
cargo test --workspace
cargo clippy --workspace --all-targets
```

Çekirdek, harita ve yapay zekâ testleri doğma, saldırı maliyeti, bina
kuralları, deniz A*'sı ve bileşen kontrolü, amfibi çıkarma/geri çekilme, savaş
gemisi gaziliği, ittifak/ihanet/bağış/ambargo, ticaret gemileri ve abluka,
takımlar ve ortak zafer, silo/SAM/atom/hidrojen/MIRV ve serpinti, elenme, zafer ve aynı tohumun aynı durumu üretmesini kapsar.

Diplomasi ve ekonomi ölçümü (olay sayıları, gelir kalemleri):
`cargo run --release -p pwg-ai --example diplo_lab -- <tohum> <dakika> <zorluk 0-3> [takım 0-4] [genişlik]`
(nükleer fırlatma, önleme ve isabetleri de sayar).

## Çeviri

Oyun Türkçe ve İngilizce oynanır (Ayarlar > Oyun > Dil; anında değişir).
Kaynak dil Türkçe; çeviriler `crates/pwg-app/lang/<dil>/LC_MESSAGES/pwg-app.po`
dosyasında. Arayüzde metinler `@tr("…")`, Rust'ta `tr!("…", …)` ile yazılır
(yer tutucu `{}` ya da `{0}`; sayılar önceden biçimlenir).

```sh
python3 crates/pwg-app/lang/guncelle.py            # kataloğu koddan yenile
python3 crates/pwg-app/lang/guncelle.py --denetle  # eksik çeviri varsa hata
```

Yeni dil için `lang/<kod>/LC_MESSAGES/pwg-app.po` açıp betiği çalıştırmak ve
`i18n::LANGUAGES` listesine eklemek yeter.

## Destek ol

**Geliştiriciye destek ol:** [buymeacoffee.com/padrosum](https://buymeacoffee.com/padrosum)

Oyunun ana menüsünde de bir destek düğmesi var; tıklayınca tarayıcıda açılır.

## Lisans ve atıf

Kaynak **AGPL-3.0-or-later**. Kurallar ve oynanış
[OpenFrontIO](https://github.com/openfrontio/OpenFrontIO) projesinden
uyarlanmıştır (AGPL-3.0). Arşivden indirilen haritalar OpenFront Inc. ve
katkıcılarınındır, CC BY-SA 4.0 ile kullanılır; depoya ve pakete harita
konmaz, yalnız oyuncu isteyince indirilir.

Kütüphaneler: wgpu, glam, serde, ron, anyhow, thiserror, bytemuck
(MIT/Apache-2.0); Slint (GPL-3.0 / royalty-free). Barlow ve Barlow Condensed
yazı tipleri SIL OFL 1.1 (`crates/pwg-app/ui/fonts/OFL.txt`). Müzik "Cephe
Hattı" PWG için kodda bestelenip sentezlendi, projenin lisansını taşır.

İnceleme yöntemi: [morluto/rea](https://github.com/morluto/rea) ile kaynak ve
çalışma zamanı davranışı izlenerek kurallar çıkarıldı.
