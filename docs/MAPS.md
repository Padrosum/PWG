# Haritalar

## Prosedürel

`Map::generate(seed, genişlik, yükseklik, kara_oranı)` değer gürültüsü, kıyı
sapması ve yükseklik eşikleriyle ada kıtaları üretir. Menüdeki üç boyut
512×320, 1024×640 ve 2048×1280'dir. Üretim tohumludur; aynı tohum aynı haritayı
verir.

## OpenFront harita paketleri

Pbattle, OpenFront'un ikili harita biçimini okuyabilir. Biçim:

- `manifest.json` → `map.width`, `map.height` (ayrıca `map16x`, `map4x`).
- `map.bin` → genişlik × yükseklik bayt. Her bayt:

| Bit | Anlam |
|---|---|
| 7 | kara |
| 6 | kıyı |
| 5 | okyanus |
| 0-4 | yükseklik (31 = geçilmez kaya) |

Kıyı bitleri yüklenirken yeniden hesaplanır.

```rust
let map = pbattle_map::Map::openfront(std::path::Path::new("/yol/maps/world"))?;
```

Harita verisi telif hakkı nedeniyle depoda tutulmaz. OpenFront deposundan
`resources/maps/<ad>/manifest.json` ve `map.bin` kopyalanır; varlık lisansı
CC BY-SA 4.0'tır.

## Sınırlar

- En çok 4096 × 4096 kare.
- Geçilmez kareler sahiplenilemez; saldırı ve nükleer yörünge geçirmez.
- Harita dünya koordinatlarında 1 kare = 1 birimdir; ölçek yoktur.

## Harita arşivi (menü, `H`)

Arşiv penceresinin iki sekmesi var:

- **Arşivim:** `$XDG_DATA_HOME/pbattle/maps/<kimlik>/` altındaki paketler
  (`manifest.json`, `map.bin`, varsa `map16x.bin`). **Klasörden ekle**
  masaüstü klasör seçicisini (XDG portalı) açar; klasör önce okunabilirliği
  denetlenip arşive kopyalanır. Kimlik klasör adından türer (`Büyük Şehir`
  → `buyuk-sehir`), çakışırsa `-2`, `-3` eklenir.
- **OpenFront:** depo içerik listesinden (GitHub API) haritalar. Liste
  `$XDG_CACHE_HOME/pbattle/openfront/katalog.json` dosyasında yedi gün tutulur;
  çevrimdışıyken eski liste kullanılır. Yalnız görünen sayfanın `manifest.json`
  ve `map16x.bin` dosyaları önbelleğe iner. Tıklanan harita arşive iner ve
  okunabildiği denetlenmeden arşive girmez (yarım indirme kalmaz).

Küçük resimler `pbattle_map::thumbnail` ile oyundaki kuşak renkleri ve kaba
kabartma gölgesiyle çizilir; OpenFront'un kendi `thumbnail.webp` dosyası
kullanılmaz. Seçilen harita menüde büyük önizlemede açılır, altındaki satır
adı, boyu, kaynağı ve lisansı gösterir.

Ağ işleri `curl` ile ayrı iş parçacığında yapılır; oyun döngüsü beklemez.
Kenarı 4096'yı aşan haritalar (ör. `amazonriver`, 5536 × 276) katalogda
görünür ama indirilmez.

OpenFront bazı haritalarda oynanmayan karayı yükseklik 31 (geçilmez) ile
işaretler; Benelux'ta karanın yaklaşık yarısı böyledir. Bu alanlar oyunda ve
küçük resimde açık taş rengiyle görünür.
