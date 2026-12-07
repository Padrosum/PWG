# Mimari

Pbattle tek süreçli, çevrimdışı bir oyundur. Simülasyon çizimden ayrıdır ve
sabit adımlarla ilerler.

```
Slint olayları ──► pbattle-app ──► pbattle-ai (her tick)
                        │
                        ├──► pbattle-core (tick, 100 ms)
                        │        └── pbattle-map (arazi, SeaNav deniz A*'sı)
                        │
                        └──► pbattle-render (ekran dışı RGBA8 harita dokusu)
                                 └──► wgpu ──► Vulkan/GL
```

## İlkeler

1. **Çekirdek çizimi bilmez.** `pbattle-core` yalnızca `pbattle-map`,
   `serde` ve `thiserror` kullanır. Pencere, GPU, Slint yoktur.
2. **Simülasyon deterministiktir.** Tüm rastgelelik `Pcg32` iledir; tohum
   kayda yazılır. Aynı tohum ve aynı girişler aynı durumu üretir (test:
   `deterministic_ticks`).
3. **Tek yazma yolu.** Sahiplik yalnızca `Game::conquer` üzerinden değişir.
   Sınır kümeleri, kare sayıları ve yapı devri aynı yerde güncellenir.
4. **Kare başına iş sabittir.** Saldırılar tick bütçesiyle sınırlanır; bir
   tick'te alınan kare sayısı cephe boyuyla ölçeklenir.

## Çekirdek

- `owner: Vec<PlayerId>` — her karenin sahibi, `u16::MAX` tarafsız.
- `borders: Vec<HashSet<u32>>` ve `shores: Vec<HashSet<u32>>` — oyuncu başına
  kara sınırları ve kıyı kareleri. Saldırı tohumlama, yapay zekâ teması ve
  amfibi kalkış noktaları buradan okunur.
- `Attack` — hedef, asker, cephe `HashSet`'i ve öncelik kuyruğu. Tick başına
  bütçe harcayarak kare alır; kayıplar `attack_logic` ile hesaplanır.
- `Unit` — şehir, savunma noktası ve liman. İnşaat tick sayacı, ele geçirilince
  devir veya yıkım.
- `Ship` & `Shell` — taşıma gemileri (çıkarma, köprübaşı, geri çekilme), savaş
  gemileri (devriye, hedef önleme, topçu menzili, onarım, gazilik) ve topçu
  mermileri.
- `SeaNav` (`pbattle-map`) — su/kara bağlı bileşenleri, kıyı uzaklığı (derinlik),
  4×4 kaba-ince deniz A*'sı ve görüş hattı kıyı yumuşatma. `Map` üzerinde
  `OnceLock<Arc<SeaNav>>` olarak tembel hesaplanır ve kayıtlara yazılmaz.

Simülasyon 10 Hz'dir. Görünüm katmanı hız çarpanına göre birden fazla tick
çalıştırır (1×, 2×, 3×) ve kare başına en fazla 8 tick ile sınırlar.

## Çizim

- Arazi `R8Uint`, sahiplik `R16Uint` dokularıdır; yalnızca değişince yüklenir.
- Tek tam ekran üçgen, Slint ile paylaşılan `wgpu::Device` üzerinde ekran dışı
  `Rgba8Unorm` dokusuna çizilir ve `Hud.map-image` olarak arayüzün altına konur.
- Parça gölgelendirici dünya koordinatını geri hesaplar, dört komşuyu okur;
  sınır, kıyı, su derinliği/göl ayrımı ve yükseklik rengini üretir.
- Kamera merkez + kare başına piksel ile tanımlıdır; ekran→dünya dönüşümü
  kırpma, gemi seçimi ve yakınlaştırma çapası için kullanılır.
- Küçük harita 500 ms'de bir CPU'da üretilip Slint piksel tamponuna yazılır;
  aktif gemiler küçük haritada da işaretlenir.

## Arayüz

Slint (`crates/pbattle-app/ui/app.slint`, `theme.slint`) pencereyi, "harekât
masası" panellerini, harita üstü etiket/yapı/gemi/mermi katmanlarını ve giriş
olaylarını yönetir. Panel dışındaki tıklamalar ve tekerlek hareketleri
`map-ta` üzerinden kameraya, gemi seçimine veya harita eylemlerine iletilir.

## Kayıt

`Game` tümüyle `serde` ile RON'a yazılır: arazi, sahiplik, oyuncular, yapılar,
saldırılar ve PRNG durumu. Varsayılan yol
`$XDG_DATA_HOME/pbattle/save.ron` (yoksa `~/.local/share/pbattle/save.ron`).

## Başarım

- 2048×1280 harita ≈ 2,6 M kare; sahiplik 5 MB, arazi 2,6 MB.
- Çizim kare sayısından bağımsızdır (tek geçiş).
- Sahiplik dokusu her simülasyon karesinde yeniden yüklenir; 2,6 M karede
  kopya ~5 MB, 60 FPS'te ~300 MB/s — masaüstü GPU'lar için sıradan.
- Yapay zekâ her tick tüm oyuncuları gezmez; oyuncu başına 3-5 tick'te bir
  düşünür ve sınırlı sayıda aday tarar.

## Sınama

Birim testleri `crates/*/tests` ve modül içi testlerdedir. Görsel doğrulama
için `--auto` bayrağı oyunu açar, rastgele doğar ve tam ekran başlar.
