# Kurallar ve kaynakları

Bu dosya, simülasyondaki sayısal kuralları ve OpenFront kaynağındaki
karşılıklarını listeler. Referanslar `openfrontio/OpenFrontIO` deposunun
`main` dalınadır (2026-12 incelemesi).

## Uyarlama ilkeleri

- Bütün oyun tek oyunculudur; "Bot" ve "Ulus" aynı yapay zekâyı farklı
  çarpanlarla kullanır.
- Tren, MIRV, SAM ve nükleer silahlar henüz dışarıdadır. İttifak ve ticaret
  gemileri Pbattle'a göre uyarlandı (aşağıda "Diplomasi" ve "Ekonomi").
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
üst sınır 100.000.000 (`goldAdditionRate`). Pbattle bunlara toprak, maden, nehir
ve ticaret kalemlerini ekler (aşağıda "Ekonomi"). Yapılar ele geçirilince el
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

## Nehirler, ikmal ve zorluk (Pbattle'ın kendi kuralları)

- **Nehir üretimi:** Kara karelerinde 5. bit (sudaki okyanus biti) nehir
  işaretidir (`RIVER_BIT`); OpenFront harita biçimiyle çakışmaz. Bütün sulardan
  öncelikli taşkın (priority flood) yapılır: kareler yükseklik sırasıyla işlenir,
  her kare kendisine ulaşılan komşusuna akar. Yükseklik `0,6·mag + 0,09·suya
  uzaklık + 9·eğik gürültü`dür. Kıyıya doğru eğim geniş çukurları önler: çukurda
  akış düz çizgi olur. Gürültü kafes eksenine yapışmasın diye 37° döndürülür.
  Düzlükteki eşitlikler kare numarasıyla değil, adım sayısı ve rastgele bir
  payla bozulur. Kaynaklar yükseklik 14-29 arası, suya en az `kenar/24` adım
  uzak karelerdir; sayı `kara/30.000 × yoğunluk`. Kollar birleşince akış dik
  komşuya da taşar, nehir iki kare genişler.
  (Önce Dijkstra en ucuz yol denendi: düzgün maliyet alanında jeodezikler
  cetvel gibi düz çıktı.)
- **Nehir geçişi:** Nehir karesini almak kayıpta `×1,8`, sürede `×3`. Süre
  çarpanı tarafsız topraktaki `[5, 100]` kırpmasından sonra uygulanır; yoksa
  büyük ordu nehri hiç hissetmezdi. Ölçüm: 60 tickte nehir ötesinde 298 yerine
  246 kare (tek karelik nehir yaklaşık üç sütunluk zaman).
- **Nehir geliri:** Sahip olunan her nehir karesi tick başına `+0,5` altın.
- **İkmal hattı:** Düşman toprağında alınan her kareye bir derinlik yazılır:
  saldırganın komşu karelerinden en sığının bir fazlası. Saldırıdan önceki toprak
  ve ele geçirilen kasaba ya da kale 0'dır (ileri üs). Derinlik `supply_range`
  (olağan 35) üstüne çıkınca kayıp `1 + (d - menzil)/menzil` ile artar (tavan
  `×3`), süre bunun yarısı kadar. Tarafsız toprağa uygulanmaz. Ölçüm (200×12
  şerit, aynı ordu): ikmalsiz cephe 199. sütuna varır, ikmalli 130'da tükenir,
  yol üstündeki kasabayla 166'ya uzanır.
- **Zorluk:** Asker ve büyüme çarpanları çekirdekte (`Difficulty`), karar biçimi
  `pbattle_ai::Profile`'da:

  | | Kolay | Normal | Zor | Acımasız |
  |---|---|---|---|---|
  | Düşünme aralığı (tick) | 8 | 4 | 3 | 2 |
  | Yedek (barış / saldırı altında) | %45 / %60 | %30 / %45 | %26 / %40 | %22 / %35 |
  | Saldırı eşiği (düşman/kendi asker) | 0,6 | 0,9 | 1,05 | 1,25 |
  | Gönderilen pay | %20 | %25 | %28 | %32 |
  | Noktalara yönelir, savunma kurar | hayır | evet | evet | evet |
  | İnsan oyuncuya ağırlık | ×1,25 (kaçınır) | ×1 | ×0,9 | ×0,75 (kollar) |
  | Ordu sınırı, başlangıç, büyüme | ×0,5, 12.500, ×0,9 | ×0,75, 18.750, ×0,95 | ×1, 25.000, ×1 | ×1,25, 31.250, ×1,06 |

  Ölçüm (512×320, 3 tohum, 2,5 dk, insan hiç oynamıyor): en büyük ulus kolay
  45 bin, normal 59 bin, zor 67 bin, acımasız 80 bin kare; boş duran insan
  yalnız acımasızda silinir.

## Saldırı planları (Pbattle'ın kendi kuralları)

- **Yayıl:** eski davranış. Ordunun seçilen payı gider, cephe bütün sınırda
  ilerler, tıklanan kare odak olur. Aynı hedefe süren yayılmaya eklenir.
- **Hücum:** tıklanan kareye 5 kare genişliğinde bir koridor açar; hedefin 3
  kare çevresi alınınca durur.
- **Bölge:** tıklanan noktanın çevresini (yarıçap 6, 11 ya da 18 kare) ve oraya
  uzanan 4 kare genişliğinde koridoru alır, durur.
- Planlı saldırılar ayrı saldırıdır, yayılmaya eklenmez. Bölge ya da koridor
  dışındaki kareler cepheye girmez; cephe kalmayınca saldırı biter ve artan
  asker geri döner. Koridor, saldırganın hedefe en yakın sınır karesinden çıkar.
- Gereken asker **prova** ile bulunur: oyunun bir kopyasında plan önce eldeki
  bütün askerle oynanır (yol açık mı, ne harcanır), sonra harcananın 1,2 katıyla;
  tutmazsa ×1,35 artırılarak en çok beş kez. Gönderilen, tutan miktarın 1,1
  katıdır. Az askerle saldırı daha pahalı olduğu için (savunma oranı) tek
  provayla bulunmaz. Prova büyük haritada 6 ms'nin altında sürer; fare hedefte
  180 ms duraksayınca yapılır.
- Ölçüm (60×30 düz harita, yarıçap 5): tarafsız bölge 167 kare için ~3,5 bin,
  aynı bölge 20 bin askerli düşmanda ~17,9 bin asker.

## Ekonomi (Pbattle'ın kendi kuralları)

Gelir tick başına kalemlerin toplamıdır (`Game::income`, üst çubukta altının
üstüne gelince saniyelik döküm):

| Kalem | Değer |
|---|---|
| Taban | insan/ulus 100, kabile 50 |
| Toprak | `√kare × 1` (kabileye yarısı): 10.000 kare +100, 40.000 kare +200 |
| Liman | tamamlanmış liman başına +30 |
| Maden | maden başına +40 |
| Nehir | nehir karesi başına +0,5 |
| Ticaret | varan seferlerin kayan ortalaması (`trade_rate`, tick başına %1 söner, ~100 sn pencere) |

Toprak kalemi büyümeyi ödüllendirir ama karekök yüzünden dev ülkeyi kaçırmaz.

- **Ticaret gemisi:** Her tamamlanmış liman 12 sn'de bir (`trade_interval_ticks`
  120) sefer açmayı dener; oyuncunun yoldaki ticaret gemisi liman başına 2'yi
  geçmez. Hedef, aynı denizdeki başka bir ulusun limanıdır; müttefik ve dost
  limanlar ağırlıklı seçilir (taban 4, müttefik +6, tutum/25 en çok ±). Ambargo
  (iki yönden biri) ya da süren savaş seferi engeller.
- **Yük:** `4.000 + 60 × rota uzunluğu`, müttefikle ×1,25. Varışta liman hâlâ
  alıcınınsa ve ticaret açıksa **iki taraf da** yük kadar altın alır; alıcının
  tutumu +1,5, gönderenin +1. Değilse yük kaybolur.
- **Gemi:** hız 1,1 kare/tick, 260 can (üç top mermisi).
- **Abluka:** Savaş gemisi ticaret gemisine yalnız sahibiyle savaştaysa ya da
  ona ambargo koymuşsa ateş eder; müttefik gemilerine hiç ateş etmez. Batırılan
  ticaret gemisinin yükünün yarısı ganimettir; sahibinin tutumu -10.
- **Ölçüm** (512×320, 8 ulus + 3 kabile, 8 dk, `diplo_lab`): 4-95 sefer (deniz
  bağlantısına göre), sefer başı ~5-6 bin altın; liman sahibi ulusların ticaret
  kalemi tick başına 20-225, yani taban gelirle aynı mertebede.

## Diplomasi (OpenFront ittifak kuralları üstüne Pbattle'ın tutum sistemi)

- **Teklif:** `propose_alliance` 15 sn (`alliance_request_ticks` 150) bekler.
  Karşılıklı teklif hemen ittifak olur. Ret ya da cevapsızlık aynı ulusa 60 sn
  (cevapsızlıkta 30 sn) yeni teklif yasağı getirir. Kabileler diplomasiye
  katılmaz. Bir ulusun en çok 3 müttefiki olur.
- **İttifak:** 5 dk (`alliance_ticks` 3000). Son 60 sn'de uzatma teklif edilir,
  kabul edilirse süre yeniden 5 dk olur. İttifak kurulunca aralarındaki kara
  saldırıları geri çağrılır (asker iade), çıkarma gemileri geri döner. Müttefike
  saldırı ve çıkarma `ActionError::Allied` ile reddedilir.
- **İhanet:** `betray` ittifakı süresinden önce bozar. Hain 45 sn
  (`traitor_ticks` 450) boyunca savunmada kayıp çarpanı `×0,5` alır (ona
  saldıran yarı kayıp verir; savunma noktası ve kale çarpanının üstüne
  çarpılır). Kurbanın tutumu -80, herkesinki -25; kurbana +6 (acıma). Hain aynı
  kurbana 3 dk teklif edemez.
- **Ambargo:** tek taraflı; iki yönden biri varsa ticaret yok. Konan tarafın
  tutumu -15, kaldırılınca +5.
- **Bağış:** yalnız müttefike; asker alıcının ordu sınırına sığdığı kadar gider.
  Alıcının tutumu, bağışın onun varlığına oranıyla artar (en çok +20).
- **Tutum** (`opinion`, -100..100, a'nın b'ye bakışı): saldırı başlatılınca
  hedefin gözünde -12, süren saldırı her saniye -1,2; ittifak kurulunca +18
  (uzatmada +6), müttefikler saniyede +0,2; ret -4. Her 5 sn'de %2 söner (yarı
  ömür ~3 dk). Sözle: Dostça ≥45, Ilımlı ≥12, Tarafsız, Soğuk, Düşmanca ≤-45.
- **Yapay zekâ** (`pbattle_ai::diplomacy`, 3 sn'de bir, yalnız uluslar):
  - Teklif puanı: `tutum/100 + (güç oranı - 1)·0,25 [-0,25, 0,3] + ortak düşman
    0,3 - ona saldırıyorsam 0,35 - müttefik başına 0,15 - hain 0,6 - insana
    (1 - insan_ağırlığı) - önde gidene (pay - 0,45)·2 + uzatma 0,2`, ±0,15 zar;
    >0 ise kabul. Kolay uluslar insana daha kolay, Acımasızlar daha zor evet der.
  - Biten ittifakı puan >0 ise uzatır; kendinden güçlü biri saldırıyorsa (ya da
    yalnızsa, ara sıra) komşulardan en yüksek puanlıya teklif eder.
  - Tutum < -45 ise ambargo koyar, > -15 olunca kaldırır.
  - Saldırı altındaki müttefikine (tutum ≥15) ordusu boşalmışsa asker, kendisi
    zenginse altın yollar.
  - İhanet zorluğa bağlıdır (`Profile::treachery`: Kolay 0, Normal 0,2, Zor 0,3,
    Acımasız 0,45): müttefik en az 60 sn'liktir, sınırdaştır, ordusu kendisininkinin
    bu oranının altındadır, tutumu `35 + 60·treachery` altındadır; 3 sn'de %12
    şansla bozar ve saldırır. Saldırı hedefi seçerken hain ×0,7, nefret edilen
    komşu en çok ×0,5 cazip; sevilen komşu ×(1 + tutum/100) caydırıcı.
  - Ölçüm (8 dk, 3 tohum): 3-6 ittifak, 0-2 uzatma, Kolay ve Normal'de ihanet
    yok, Zor ve Acımasız'da 1-2 ihanet.

## Stratejik silahlar (OpenFront temelli, Pbattle ölçeğinde)

| Yapı / silah | Fiyat | Not |
|---|---|---|
| Füze silosu | 1M × (n+1), en çok 3M; 5 adet | 10 sn'de kurulur, her atıştan sonra 30 sn dolar |
| SAM rampası | 750K × (n+1), en çok 2,25M; 5 adet | 30 sn'de kurulur, 70 kare menzil, atıştan sonra 75 sn dolar |
| Atom bombası | 500K | iç yarıçap 8, dış 18 kare |
| Hidrojen bombası | 2,5M | iç 24, dış 42 kare |
| MIRV | 10M | yolun yarısında hedef ülkeye 16-80 başlık (her biri iç 3, dış 7) |

- Fırlatma hedefe en yakın hazır silodan olur; füze 1,5 kare/tick hızla, en az
  3 sn uçar. Kendi toprağına, müttefike, doğma korumasındakine atılamaz; MIRV
  yalnız bir ülkeye atılır. Hedef ülkenin tutumu -60, öteki ulusların -12 düşer.
- **SAM:** atom ve hidrojen bombasını iniş evresinde (yolun ikinci yarısı),
  hedef noktası rampanın 70 karesi içindeyse vurur; en yakın hazır rampa atar.
  Saldıranın kendisi ve müttefiklerinin rampaları ateş etmez. MIRV ve
  başlıkları durdurulamaz.
- **Patlama:** iç yarıçapta her kara karesi tarafsızlaşır ve yapılar yıkılır;
  dışa doğru olasılık 0,8'den sıfıra iner. İç yarıçaptaki gemiler batar.
  Toprağının p payını kaybeden oyuncunun ordusu `min(1, 1,5·p)` oranında erir.
  Yıkılan yapının maliyet basamağı geri iner.
- **Serpinti:** bütün etki alanına düşer; merkezde 120 sn, kenarda 60 sn sürer
  ve doğrusal söner. Serpintili kareye saldırı taze serpintide 2 kat kayıp, 1,8
  kat süre ister (nehir çarpanıyla çarpılır). Haritada renk solar ve zehirli
  yeşile çalar; yakınlaşınca çapraz tarama görünür.
- **Yapay zekâ:** 4. dakikadan sonra, düşmanın silosu varsa toprağına göre 1-3
  SAM kurar ve bunun için altın biriktirir. Normal atom, Zor hidrojen (atomu
  yalnız acil durumda), Acımasız MIRV kullanır; kurban en büyük (insan
  çarpanıyla) ve en az kendisi kadar büyük ülkedir, SAM menzilindeki ve
  patlaması kendi toprağına taşan hedefler seçilmez.
- Yeni oyun ayarlarından kapatılabilir (`Rules::nukes`).

## Takımlar ve ortak zafer (Pbattle'ın kendi kuralları)

- **Takım modu** (`Rules::teams` 2-4): insan 0. takımdadır, uluslar sırayla
  1, 2, ..., 0 takımlarına dağılır; kabileler takımsızdır. Takım arkadaşları
  oyun başından süresiz müttefiktir (`until = u64::MAX`), ihanet edemez
  (`ActionError::Teammate`), takım dışında ittifak kurulmaz (`TeamMode`).
- **Ortak zafer** (`coalition_win`, olağan açık): bir oyuncunun koalisyonu,
  ittifak zinciriyle ona bağlı sağ oyunculardır. Serbest oyunda sağ kalan herkes
  tek koalisyondaysa oyun ortak zaferle biter. Takım oyununda takımın toprak
  toplamı zafer eşiğine sayılır. Serbest oyunda toprak toplamı sayılmaz: ölçümde
  (512×320) yapay zekâ ittifakları oyunu 3 dakikada bitiriyordu.
- Kazanan (`winner`) koalisyonun en çok toprağı olan üyesidir; bütün koalisyon
  `winners` listesindedir. Tek başına eşiği geçen oyuncunun müttefikleri de
  ortak zaferde sayılır.
- **Yeni oyun ayarları:** diplomasi aç/kapa, takımlar (Yok/2/3/4), ortak zafer,
  ittifak süresi (3/5/8 dk), ihanet bedeli (Hafif 20 sn ×0,75; Olağan 45 sn
  ×0,5; Ağır 90 sn ×0,35).

## Zafer

Kara karelerinin %80'i (`PERCENT_TILES_OWNED_TO_WIN`) veya tek sağ kalan.
Elenen oyuncunun yapıları ve saldırıları silinir.

## Doğma

Doğma evresi 20 saniyedir. Yapay zekâlar 300 ms'de bir, birbirinden en az 60
kare uzakta doğar; insan tıklamazsa süre sonunda rastgele boş karaya
yerleştirilir. Doğan her oyuncu 10 saniye dokunulmazdır (OpenFront 5 saniye;
tek oyunculuda ilk temas için uzatıldı).

## Tekrar (replay)

Simülasyon ve yapay zekâ yalnız oyunun tohumlanmış PRNG'sini kullanır, bu
yüzden tekrar oyunun tamamını değil yalnız iki şeyi saklar: oyunun başlangıç
durumu (`Game`, harita dahil) ve insan oyuncunun başarılı komutları
(`Command`, verildiği tick'le). Oynatırken her `tick()` çağrısından önce o
tick'in komutları uygulanır, ardından yapay zekâ kendi kararlarını aynen
yeniden verir. Kayıttaki bir komut oynatmada başarısız olursa tekrar ayrışmış
demektir; arayüz bunu bildirir. Renk paleti görünüştür, tekrara girmez.

## Bilinçli farklar

- Asker üretimi tick başına uygulanır (OpenFront'ta oyuncu yürütücüsünde).
- Botlar da genişler; OpenFront'ta kabileler yalnızca tarafsıza saldırır.
- Yapı seviyesi (şehir yükseltmesi) henüz yoktur.
- Sıradağ üretimi, yükseklik avantajı, stratejik noktalar ve hedefli saldırı
  Pbattle'a özgüdür (yukarıdaki bölüm).
- Oyuncu paletinde gri ton yoktur; dağ rengiyle karışıyordu.
- Fallout, nükleer silahlar, ittifak ve diplomasi ticareti v0.3-v0.4'e ayrılmıştır.
