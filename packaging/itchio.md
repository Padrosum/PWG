# itch.io sayfa metni

Sayfaya kopyalanacak metinler. İngilizce önce (itch.io'nun kitlesi), Türkçe
arkada. Görseller: `assets/logo.png` (kapak), `assets/screenshot-game.png`,
`assets/screenshot-menu.png`.

## Kısa açıklama (Short description, en çok ~100 karakter)

> Offline territory war on real-world maps. Out-expand, out-trade and out-bluff AI nations.

## Tür ve etiketler

- Genre: Strategy
- Tags: strategy, real-time-strategy, singleplayer, offline, map, war, diplomacy, procedural-generation, open-source, linux
- Platformlar: Windows, Linux
- Fiyat: ücretsiz (isteyen bağış yapabilir; "No payments" yerine "$0 or donate")
- Kod: https://github.com/Padrosum/PWG

---

## Açıklama (English)

**PWG: Padros' War Game** is a real-time territory war you play alone, offline.
No account, no server, no telemetry. You pick a spot on the map, and from that
moment every border is up for grabs.

### How it plays

You start as a speck of land. Your army grows on its own; you decide where it
goes. Send it into empty land to expand, or into a neighbour to take theirs.
Click a tile and the front pushes toward it like a wedge. Pick a plan: **spread**
along the whole border, **rush** a narrow corridor to one target, or take a
**zone** and pull the rest of your troops back.

The map fights back. Attacking uphill is slow and costly; downhill is cheap.
Snow-capped peaks can't be crossed except through passes. Rivers slow you down
but pay gold along their banks. The deeper you push into enemy land, the more
your supply line bleeds.

### What's in it

- **Up to 23 AI nations** plus tribes, four difficulty levels (Easy,
  Normal, Hard, Brutal). Each level changes how nations decide, not just how
  many troops they get.
- **Economy:** gold mines, cities, defence posts, ports. Ports send trade ships
  to other nations' ports; both sides get paid.
- **Diplomacy:** timed alliances, gifts of gold and troops, embargoes, and
  betrayal. Nations remember what you did to them. Betray an ally and everyone
  trusts you less. On Hard, a nation may stab a weakening ally in the back.
- **Teams:** 2 to 4 fixed teams, or a free-for-all that can end in a shared
  victory if all survivors are allies.
- **Naval war:** transport ships for landings, warships that patrol, repair and
  earn veterancy.
- **Strategic weapons:** missile silos, atom and hydrogen bombs, MIRVs that
  split into dozens of warheads, SAM sites that shoot them down. Blasts leave
  fallout behind.
- **150+ real-world maps** from the OpenFront map archive, downloaded in-game
  on demand, plus generated maps with mountains, rivers and coastlines.
- **Replays, save/load**, a deterministic simulation (same seed, same game).
- **Music and sound** composed and synthesised entirely in code.
- **Turkish and English**, switchable in-game. Colourblind palette, UI scale,
  reduced motion, full keyboard control, screen reader support.

### Install

- **Windows 10/11 (64-bit):** unzip and run `PWG.exe`. No installer. The file
  is not code-signed, so SmartScreen may warn about an unrecognised app: "More
  info" → "Run anyway".
- **Linux:** download the AppImage, make it executable, run it. Needs glibc
  2.35+ (Ubuntu 22.04 or newer) and Vulkan or OpenGL.

Settings and saves stay on your machine. The only network use is the optional
map archive.

### Credits

PWG adapts the rules of [OpenFront.io](https://github.com/openfrontio/OpenFrontIO)
(AGPL-3.0). The simulation is written from scratch in Rust; only numerical
rules and behaviour models were re-implemented. Archive maps belong to
OpenFront Inc. and their authors and are downloaded only when you ask.

PWG is free software under the AGPL-3.0. Made by Padrosum.
Source: https://github.com/Padrosum/PWG

---

## Açıklama (Türkçe)

**PWG: Padros' War Game**, tek başına ve çevrimdışı oynanan gerçek zamanlı bir
bölge savaşı. Hesap, sunucu, telemetri yok. Haritada bir yer seçersin; o andan
sonra her sınır el değiştirebilir.

### Nasıl oynanır

Bir avuç toprakla başlarsın. Ordun kendiliğinden büyür; nereye gideceğine sen
karar verirsin. Boş toprağa yollarsan genişlersin, komşuna yollarsan onunkini
alırsın. Bir kareye tıklarsın, cephe oraya kama gibi ilerler. Planını seçersin:
bütün sınır boyunca **yayıl**, dar bir koridorla tek hedefe **hücum** et, ya da
bir **bölge** al ve artan askeri geri çek.

Harita da savaşır. Yokuş yukarı saldırmak yavaş ve pahalı, yokuş aşağı ucuz.
Karlı zirveler yalnız geçitlerden aşılır. Nehirler yavaşlatır ama kıyısı altın
getirir. Düşman toprağına daldıkça ikmal hattın kanar.

### İçinde neler var

- **23'e kadar yapay zekâ ulusu** ve kabileler; dört zorluk (Kolay, Normal,
  Zor, Acımasız). Zorluk yalnız asker sayısını değil, ulusların karar
  biçimini de değiştirir.
- **Ekonomi:** altın madenleri, şehirler, savunma noktaları, limanlar.
  Limanlar başka ulusların limanlarına ticaret gemisi yollar, iki taraf da
  kazanır.
- **Diplomasi:** süreli ittifak, altın ve asker bağışı, ambargo ve ihanet.
  Uluslar onlara ne yaptığını unutmaz. Müttefikini satarsan herkesin sana
  güveni düşer. Zor seviyede zayıflayan müttefikini sırtından vuran da olur.
- **Takımlar:** 2-4 sabit takım ya da sağ kalanların hepsi müttefikse ortak
  zaferle biten serbest oyun.
- **Deniz savaşı:** çıkarma yapan taşıma gemileri; devriye gezen, onarılan ve
  rütbe kazanan savaş gemileri.
- **Stratejik silahlar:** füze silosu, atom ve hidrojen bombası, onlarca
  başlığa bölünen MIRV, bunları vuran SAM rampaları. Patlama geride serpinti
  bırakır.
- **150'yi aşkın gerçek dünya haritası** (OpenFront arşivi, oyunda istenince
  iner) ve dağı, nehri, kıyısıyla üretilen haritalar.
- **Tekrar, kayıt/yükleme**; deterministik simülasyon (aynı tohum, aynı oyun).
- Tamamen kodda bestelenmiş ve sentezlenmiş **müzik ve ses efektleri**.
- **Türkçe ve İngilizce**, oyun içinden değişir. Renk körü paleti, arayüz
  ölçeği, hareketi azaltma, tam klavye denetimi, ekran okuyucu desteği.

### Kurulum

- **Windows 10/11 (64 bit):** zip'i açıp `PWG.exe`'yi çalıştır, kurulum yok.
  Dosya imzasız olduğundan SmartScreen uyarabilir: "Ek bilgi" → "Yine de
  çalıştır".
- **Linux:** AppImage'ı indir, çalıştırılabilir yap, aç. glibc 2.35+ (Ubuntu
  22.04 ve sonrası) ile Vulkan ya da OpenGL gerekir.

Ayarlar ve kayıtlar bilgisayarında kalır. Ağı kullanan tek şey isteğe bağlı
harita arşivi.

### Emeği geçenler

PWG, [OpenFront.io](https://github.com/openfrontio/OpenFrontIO) kurallarının
(AGPL-3.0) bir uyarlamasıdır. Simülasyon Rust ile sıfırdan yazıldı; yalnız
sayısal kurallar ve davranış modelleri yeniden uygulandı. Arşiv haritaları
OpenFront Inc. ve yazarlarınındır, yalnız sen isteyince iner.

PWG, AGPL-3.0 lisanslı özgür yazılımdır. Yapan: Padrosum.
Kaynak: https://github.com/Padrosum/PWG
