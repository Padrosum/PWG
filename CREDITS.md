# Katkılar ve lisanslar

## OpenFrontIO

- Kaynak: https://github.com/openfrontio/OpenFrontIO
- Lisans: AGPL-3.0
- Kullanım: oynanış kuralları, sayısal denge sabitleri ve saldırı çözümü
  incelenip Rust ile yeniden uygulandı. Kod kopyalanmadı; formüller
  `docs/MECHANICS.md` içinde kaynak dosya ve işlev adlarıyla izlenir.
- Haritalar: menüdeki harita arşivi OpenFront deposunun
  `resources/maps/<ad>/` klasöründen `manifest.json`, `map.bin` ve
  `map16x.bin` dosyalarını oyuncu isteyince indirir. Bu varlıklar
  OpenFront Inc. ve katkıcılarınındır, CC BY-SA 4.0 ile lisanslıdır
  (OpenFront `LICENSING.md`). Pbattle bunları depoda ya da pakette dağıtmaz;
  menüdeki önizleme satırı kaynağı ve lisansı gösterir.

## REA

- Kaynak: https://github.com/morluto/rea
- Lisans: MIT
- Kullanım: inceleme yöntemi. `rea` CLI ile kaynak ağacı ve çalışma zamanı
  davranışı incelendi; kurallar kanıtlarıyla çıkarıldı.

## Kütüphaneler

| Kütüphane / Varlık | Lisans |
|---|---|
| wgpu | MIT/Apache-2.0 |
| Slint (`slint`, `slint-build`) | GPL-3.0 / Royalty-free |
| Barlow, Barlow Condensed yazı tipleri | SIL OFL 1.1 (`crates/pbattle-app/ui/fonts/OFL.txt`) |
| glam | MIT/Apache-2.0 |
| serde, serde_json, ron | MIT/Apache-2.0 |
| anyhow, thiserror, bytemuck | MIT/Apache-2.0 |

## Pbattle

Kaynak AGPL-3.0-or-later. Ağ üzerinden sunulan değiştirilmiş sürümlerde de
kaynağın açılması gerekir.

## Müzik

"Cephe Hattı" (`crates/pbattle-audio/src/compose.rs`) Pbattle için kodda
bestelenip sentezlendi: örnek, kayıt ya da üçüncü taraf malzemesi yoktur.
Projenin lisansını (AGPL-3.0-or-later) taşır.
