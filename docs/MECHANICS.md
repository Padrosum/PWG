# Kurallar ve kaynakları

Bu dosya, simülasyondaki sayısal kuralları ve OpenFront kaynağındaki
karşılıklarını listeler. Referanslar `openfrontio/OpenFrontIO` deposunun
`main` dalınadır (2026-12 incelemesi).

## Uyarlama ilkeleri

- Bütün oyun tek oyunculudur; "Bot" ve "Ulus" aynı yapay zekâyı farklı
  çarpanlarla kullanır.
- İttifak, ticaret gemileri, tren, MIRV, SAM ve nükleer silahlar henüz dışarıdadır.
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
| Liman | `125.000·2^n`, en çok 1.000.000 | 3 sn | aynı |
| Savaş gemisi | `250.000·(aktif+1)`, en çok 1.000.000 | anında (limandan) | aynı |
| Şehir / Savunma / Liman sınırı | 15 / 10 / 10 | — | `maxCities` |
| Savaş gemisi sınırı | 10 | — | — |
| Yapılar arası en az mesafe | 15 kare | — | `Config.structureMinDist` |

Altın geliri: insan/ulus tick başına 100, bot 50, tamamlanmış liman başına +30;
üst sınır 100.000.000 (`goldAdditionRate`). Yapılar ele geçirilince el
değiştirir; inşaat hâlindeki yapı yıkılır ve sayaç iade edilir.

## Deniz (v0.2)

- **Bileşen kontrolü ve deniz A*'sı:** Su kareleri 4-komşulukla bileşenlere
  ayrılır; 64 kareden büyük veya okyanus bitli sular gezilebilirdir. Farklı su
  bileşenleri arama yapmadan reddedilir. A* kıyıya yakın kareleri cezalandırır
  ve bulunan rota görüş hattıyla (supercover string pulling) yumuşatılır.
- **Liman:** Yalnızca gezilebilir suya bakan kıyı karesine kurulur. Savaş
  gemisi üretimini açar, o denizden kalkan taşıma gemilerine +%25 hız verir ve
  liman yakınındaki savaş gemilerinin onarımını %50 hızlandırır.
- **Taşıma gemisi:** Birlikleri deniz üzerinden hedef kıyıya taşır (`1,25`
  kare/tick, limandan `×1,25`, `220` can). Varışta kıyı köprübaşı kurup
  saldırı başlatır; sefer sırasında geri çekilirse (`R`) kalkış kıyısına dönüp
  askerleri iade eder.
- **Savaş gemisi:** Tamamlanmış limandan çıkar (`1000` can, `45` kare menzil,
  `125` mermi hasarı, `1,0` sn yükleme, `28` kare devriye yarıçapı). Menzildeki
  düşman taşıma ve savaş gemilerine ateş eder, devriye çevresindeki düşmanları
  önler. 5 sn çatışma dışında yavaşça onarılır.
- **Gazilik:** Düşman gemisi batırdıkça savaş gemisi rütbe kazanır:
  - 1+ batırma (**Kıdemli ★**): +%15 can/hasar, +%10 hız
  - 3+ batırma (**Gazi ★★**): +%35 can/hasar, +%20 hız, -%15 yükleme süresi
  - 6+ batırma (**Seçkin ★★★**): +%60 can/hasar, +%30 hız, -%25 yükleme süresi, +%15 menzil
  - Ganimet: taşıma batırma +25.000, savaş gemisi batırma +75.000 altın.

## Arazi, stratejik noktalar ve hedefli saldırı (Pbattle'ın kendi kuralları)

Bu bölümdeki kurallar OpenFront'ta yoktur; değerler `Rules` içinde ayarlanabilir
ve eski kayıtlar varsayılanlarla açılır.

- **Sıradağlar:** Prosedürel haritada yükseklik, kıta gövdesi ile keskinleştirilmiş
  sırt gürültüsünün karışımıdır. Sınıflar kara üzerindeki yüzdeliklerle atanır:
  yaklaşık %58 ova, %26 yayla, %13 dağ, %3 geçilmez zirve. Doğal geçitler ayrı bir
  gürültüyle açılır; zirveler bir kara parçasını kopuk ceplere bölerse en ucuz yol
  0-1 BFS ile bulunup dağ karesine indirilir (`Map::carve_passes`). Böylece hiçbir
  bölge kuşatılmış doğmaz.
- **Yükseklik avantajı:** Saldırgan, hedef kareye komşu en yüksek karesinden
  ölçülür. Yokuş yukarı her yükseklik basamağı kaybı `%4` artırır (en çok `×2`),
  hızı yarısı kadar düşürür (en çok `×1,5`). Yokuş aşağı kayıp `%2,4`/basamak azalır
  (en az `×0,75`). OpenFront'un arazi büyüklüğü (`mag`) çarpanına eklenir.
- **Stratejik noktalar:** Oyun başında ayrı bir tohum akışıyla yerleştirilir; inşa
  edilemez, toprağıyla birlikte el değiştirir. Her türden `kara/45.000` adet
  (3 ile 16 arası), aralarında harita boyuna göre 18-70 kare.
  | Nokta | Yer | Etki |
  |---|---|---|
  | Altın madeni | Yükseklik ≥ 12 | Tick başına +40 altın (+400/sn) |
  | Kale | Dağ/yayla, 4 kare içinde zirve | 18 kare içinde saldırı kaybı ×3, hız ×2 (savunma noktasıyla toplanmaz, büyüğü geçer) |
  | Kasaba | İç ova | Ordu üst sınırı +120.000 |
- **Hedefli saldırı:** Tıklanan kare saldırının odağı olur. Cephe kareleri, odağa
  uzaklıkları kadar (`0,6` tick/kare, ±%5 zar payıyla) geç sıraya girer; cephe kama
  gibi odağa ilerler, odak alınınca normal yayılmaya döner. Süren saldırıya yeni
  tıklama odağı günceller. Odak yalnız yön verir: aynı askerle alınan toprak ve
  kare başı kayıp değişmez. Yapay zekâ uluslar yakındaki sahipsiz ya da düşman
  noktalara odaklanır, yanında nokta olan komşuyu daha cazip hedef sayar.
- **Katman sınırı:** Bir tickte alınan karenin komşuları ancak sonraki tickte
  alınabilir; cephe tick başına en çok bir kare derinleşir. Bu olmadan odaklı
  saldırı tek karelik bir iğne gibi hedefe fırlıyordu (177 kare 0,6 sn'de; düşman
  toprağında 110 kare 0,4 sn'de). İğne cepheyi uzatıp kare başı maliyeti düşürdüğü
  için kendi kendini de hızlandırıyordu.
- **Kuşatılan kareler:** Üç yanı saldırganın olan cephe karesi kuyrukta öne alınır;
  dört yanı da aynı oyuncunun olan tek tarafsız kare kendiliğinden katılır. Asker
  biterken geride delik kalmaz.
- **Ölçüm aracı:** `cargo run --release -p pbattle-core --example focus_lab -- <klasör> [real]`
  odaklı/odaksız saldırıyı ova, düşman, geçit ve gerçek harita senaryolarında
  çalıştırıp tick başına ölçüm (`.tsv`) ve kare görüntüsü (`.ppm`) yazar.
- **Öncelik zarı:** Cephe önceliğindeki zar sürekli değerlidir. Önceki tam sayı zar
  eşitlikleri kare numarasıyla bozuyor, her saldırıyı haritanın kuzeybatısına
  kaydırıyordu.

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
- Yapı seviyesi (şehir yükseltmesi) henüz yoktur.
- Sıradağ üretimi, yükseklik avantajı, stratejik noktalar ve hedefli saldırı
  Pbattle'a özgüdür (yukarıdaki bölüm).
- Oyuncu paletinde gri ton yoktur; dağ rengiyle karışıyordu.
- Fallout, nükleer silahlar, ittifak ve diplomasi ticareti v0.3-v0.4'e ayrılmıştır.
