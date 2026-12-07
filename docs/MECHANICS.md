# Kurallar ve kaynakları

Bu dosya, simülasyondaki sayısal kuralları ve OpenFront kaynağındaki
karşılıklarını listeler. Referanslar `openfrontio/OpenFrontIO` deposunun
`main` dalınadır (2026-12 incelemesi).

## Uyarlama ilkeleri

- Bütün oyun tek oyunculudur; "Bot" ve "Ulus" aynı yapay zekâyı farklı
  çarpanlarla kullanır.
- İttifak, ticaret, tren, MIRV, SAM, nükleer ve deniz taşıtları v0.1 dışıdır.
- Sunucu/istemci ayrımı yoktur; niyet doğrudan `Game` çağrısıdır.

## Ordu

| Kural | Pbattle | OpenFront kaynağı |
|---|---|---|
| Ordu üst sınırı | `2·(n^0.6·1000 + 50.000)`; Bot `/3`, Ulus zorluğa göre `×0.5/×0.75/×1` | `packages/engine-lib/src/configuration/Config.ts` `troopCap` |
| Şehir bonusu | Şehir başına +250.000 | aynı dosya, `cityTroopIncrease` |
| Büyüme | `(10 + asker^0.73/4) · (1 − asker/sınır)`; Bot `×0.5`, Ulus `×0.9-1.0` | aynı dosya, `troopIncreaseRate` |
| Başlangıç askeri | İnsan 25.000, Ulus 12.500/18.750/25.000, Kabile 10.000 | `packages/engine/src/configuration/EngineConfig.ts` `startManpower` |
| Saldırı oranı | İnsan %20 (kaydırıcı %5-100), yapay zekâ %5 | `attackAmount` (insan `/5`, bot `/20`) |
| Elenen hedef | İlk karede tümüyle düşer (<100 kare) | `AttackExecution.ts`, `INSTANT_CONQUEST_TILES` |

## Saldırı çözümü

`attack_logic` OpenFront'un formülünü birebir uygular
(`EngineConfig.ts` `attackLogic`):

```
kayıp = mag · clamp(düşman_asker/saldırı_asker, 0.6, 2)
        · (0.463 · büyük_saldırgan · büyük_savunucu + 0.0039 · düşman_yoğunluğu)
hız   = (clamp(oran, 0.82, 7.5) / 8.55) · kare_maliyeti
        · büyük_saldırgan_hız · büyük_savunucu / cephe
```

- Arazi: ova `mag 80 / maliyet 16.5`, yayla `100/20`, dağ `120/25`.
- Savunma noktası 30 kare içinde: kayıp `×5`, hız `×3` (dolayısıyla daha yavaş).
- Büyük bölge bonusu, `log(kare)` üzerinde 300.000 ortalamalı sigmoid; saldırgan
  için 0,7, savunucu için 0,3 derinlik (hızda saldırgan 0,73).
- Bot savunucusuna insan/ulus saldırısı: kayıp `×0.7`.
- Tarafsız saldırıda kayıp `mag/5` (bot için `/10`), hız
  `clamp(2000·maliyet/asker, 5, 100) / (2·cephe)`.

Saldırı, cephedeki kareleri önceliğe göre tüketir. Öncelik, komşu sahipliği ve
arazi yüksekliğiyle artar; böylece saldırı dağınık çizgiler değil dolu bölgeler
oluşturur.

## Altın ve yapılar

| Yapı | Maliyet | İnşaat | Kaynak |
|---|---|---|---|
| Şehir | `125.000·2^n`, en çok 1.000.000 | 2 sn | `EngineConfig.unitCost` |
| Savunma noktası | `50.000·(n+1)`, en çok 250.000 | 5 sn | aynı |
| Şehir sınırı | 15 | — | `maxCities` |
| Savunma noktası sınırı | 10 | — | — |
| Yapılar arası en az mesafe | 15 kare | — | `Config.structureMinDist` |

Altın geliri: insan/ulus tick başına 100, bot 50; üst sınır 100.000.000
(`goldAdditionRate`). Yapılar ve şehirler ele geçirilince el değiştirir;
inşaat hâlindeki yapı yıkılır.

## Zafer

Kara karelerinin %80'i (`PERCENT_TILES_OWNED_TO_WIN`) veya tek sağ kalan.
Elenen oyuncunun yapıları ve saldırıları silinir.

## Doğma

Doğma evresi 20 saniyedir. Yapay zekâlar 300 ms'de bir, birbirinden en az 60
kare uzakta doğar; insan tıklamazsa süre sonunda rastgele boş karaya
yerleştirilir. Doğan her oyuncu 10 saniye dokunulmazdır (OpenFront 5 saniye;
tek oyunculuda ilk temas için uzatıldı).

## Bilinçli farklar

- Asker üretimi tick başına uygulanır (OpenFront'ta oyuncu yürütücüsünde).
- Botlar da genişler; OpenFront'ta kabileler yalnızca tarafsıza saldırır.
- Yapı seviyesi (şehir yükseltmesi) v0.1'de yoktur.
- Fallout, ittifak, ticaret ve deniz yoktur.
