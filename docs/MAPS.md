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

## Yol haritası

v0.5'te menüden harita klasörü seçimi, gerçek dünya paketlerinin indirilip
`$XDG_DATA_HOME/pbattle/maps` altında saklanması planlanır.
