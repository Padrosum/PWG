# Yol haritası

## v0.1 — dikey dilim (tamam)

- [x] Prosedürel harita, arazi ve sahiplik dokuları
- [x] Doğma evresi, tarafsız/düşman saldırısı, arazi kayıpları
- [x] Ordu üst sınırı, büyüme, altın, şehir ve savunma noktası
- [x] Ulus/kabile yapay zekâsı, zorluk çarpanları
- [x] Zafer, elenme, puan tablosu, küçük harita
- [x] Kayıt/yükleme, Slint arayüzü, tam ekran
- [x] Kural ve determinizm testleri

## v0.2 — deniz (tamam)

- [x] Liman yapısı ve deniz taşıtı üretimi
- [x] Kıyıya taşıma, birlik indirme, geri çekilme
- [x] Savaş gemisi devriyesi, topçu menzili, gemi sağlığı ve gazilik
- [x] Deniz A*'sı, kıyı yumuşatma, bileşen kontrolü
- [x] Taşıma/savaş gemisi çizimi ve seçim

## v0.3 — arazi ve cephe (tamam)

- [x] Sıradağlar, geçilmez zirveler, doğal ve oyulmuş geçitler
- [x] Yokuş yukarı/aşağı saldırı çarpanı
- [x] Stratejik noktalar: altın madeni, kale, kasaba
- [x] Hedefli saldırı (cephe tıklanan noktaya kama gibi ilerler)
- [x] Yapay zekânın noktalara ve odağa yönelmesi
- [x] Kabartma gölgesi, eş yükselti çizgileri, zirve taraması
- [x] Arayüzde anti-slop geçişi (`DESIGN.md`), ekran dışı harita anlık görüntüsü
- [x] Nehirler: öncelikli taşkınla akış ağı, geçiş cezası, nehir boyu gelir
- [x] İkmal hattı: düşman toprağında derinlik cezası, kasaba ve kale ileri üs
- [x] Dört zorluk (Acımasız eklendi), zorluğa bağlı yapay zekâ davranışı
- [x] Ayarlar menüsü: ses, görüntü, oyun, yeni oyun kuralları; kalıcı dosya

## v0.4 — stratejik silahlar (tamam)

- [x] Füze silosu, atom bombası, hidrojen bombası, MIRV
- [x] SAM rampası ve önleme
- [x] Fallout: saldırı kaybı ve süre çarpanı, haritada solgun yeşil tarama
- [x] Nükleer yörünge çizimi, hedef ve patlama halkaları
- [x] Yapay zekâ: tehdit altında SAM, zorluğa bağlı silo ve bomba (Normal atom, Zor hidrojen, Acımasız MIRV)

## v0.5 — diplomasi ve ekonomi (tamam)

- [x] İttifak teklifi/kabulü, süre (5 dk), uzatma, ihanet cezası (hain damgası)
- [x] Asker/altın bağışı, liman ticareti (ticaret gemileri), ambargo ve abluka
- [x] Tutum: uluslar arası bakış; saldırı, ticaret, bağış, ihanetle değişir
- [x] Yapay zekâ diplomasisi: teklif tartma, uzatma, müttefik arama, ambargo, yardım, zorluğa bağlı ihanet
- [x] Gelir kalemleri: taban, toprak (√kare), liman, maden, nehir, ticaret; üst çubukta döküm
- [x] Ortak zafer (sağ kalan herkes müttefikse) ve takım modu (2-4 takım, takım toprağı birlikte sayılır)
- [x] Diplomasi ayarları yeni oyun menüsünde: diplomasi aç/kapa, takımlar, ortak zafer, ittifak süresi, ihanet bedeli

## v0.6 — haritalar ve dağıtım (tamam)

- [x] Menüden OpenFront harita paketi içe aktarma (klasör seçici, `H` arşivi)
- [x] Gerçek dünya paketlerini indirme ve önbellek (OpenFront kataloğu, `$XDG_DATA_HOME/pwg/maps`)
- [x] Harita küçük resmi ve önizleme (oyun paletiyle `map16x.bin`'den; seçilen harita menüde)
- [x] AppImage (`packaging/appimage.sh`, Debian bookworm kapsayıcısında; çıktı GLIBC_2.35 ister, ~11 MB)

Sonraya: Flatpak ve AUR paketi; paketteki ulus adlarını ve başlangıç
noktalarını yapay zekâ uluslarına vermek; 4096'dan geniş haritalar (ör.
Amazon Nehri 5536 × 276).

## v0.7 — ses ve cila (tamam)

- [x] Müzik ("Cephe Hattı", kodda bestelendi)
- [x] Ses efekti katmanı (19 efekt kodda sentezlenir; konumlu yön ve uzaklık, ayarlarda aç/kapa ve düzey)
- [x] Saldırı planları: yayıl, hücum, bölge; provayla asker tahmini
- [x] Saldırı okları, fetih parıltısı, el değiştirme halkası, süzülen kamera (ayarlardan Kapalı / Sade / Tam)
- [x] Renk körü paleti (Okabe-Ito ve Tol, kurallara dokunmaz) ve arayüz ölçeği (%85-%150, sistem ölçeğinin üstüne); Ayarlar > Görüntü
- [x] Tekrar (replay): başlangıç durumu + oyuncu komutları, tick'e göre; yapay zekâ aynı tohumla aynı kararları verir. Menüde "Son oyunu izle", `--replay <dosya>`

## v1.0 — denge, erişilebilirlik, sürüm (tamam)

- [x] Denge geçişi ve performans bütçesi (2M karede 60 FPS)
  - [x] Simülasyon ölçümü (`cargo run --release -p pwg-ai --example perf`): 2048 × 1024, 23 ulus, 8 kabile, 5 dk. Ortalama 0,44 ms/tick, p99 2,1 ms, en kötü 4,8 ms (önce 1,35 / 25,9 / 51,6 ms)
  - [x] Deniz yolu: kaba ızgara önceden hesaplanır ve kıstakları tanır; aynı sudaki rotalar artık bulunur (2000 rastgele rotada 269 kayıp düzeldi)
  - [x] Yapı yeri seçiminde kısmi karıştırma; deniz bilgisi oyun kurulurken hazırlanır
  - [x] Çizim tarafı (`cargo run --release -p pwg-render --example frame_bench`): 2048 × 1024, 1920 × 1080 hedef, tümleşik AMD Renoir. Kare (çizim + sahiplik/değişim yüklemesi) ortalama 2,3 ms, en kötü 3,3 ms; küçük harita 0,3 ms, etiket taraması 2,9 ms. En kötü tick ile aynı kareye düşse de ~11 ms, 60 FPS bütçesinin (16,7 ms) içinde
  - [x] Denge geçişi (`cargo run --release -p pwg-ai --example balance_lab -- 32`): insanın yerine Normal profilli referans oyuncu, orta harita, 8 ulus, 3 kabile, 32 tohum. Referansın kazanma oranı Kolay/Normal/Zor/Acımasız 100/69/22/3'ten 100/72/38/16'ya; basamaklar artık eşit (~30 puan). Değişen: ulus ordu çarpanı Zor ×1 → ×0,9, Acımasız ×1,25 → ×1. Oyunlar 7-10 dakikada biter, kabile hiç kazanmaz
- [x] Erişilebilirlik ve yerelleştirme altyapısı
  - [x] Yerelleştirme: Slint `@tr` + gettext kataloğu (derlemeye gömülü), Rust tarafında aynı katalogdan `tr!`. Türkçe ve İngilizce (443 metin), Ayarlar > Oyun > Dil anında değişir; ondalık ayırıcı ve yüzde dile göre. `lang/guncelle.py` kataloğu koddan yeniler ve denetler
  - [x] Renk körü paleti, arayüz ölçeği, hareketi azaltma, tam klavye denetimi (v0.7)
  - [x] Ekran okuyucu (AccessKit): düğme, kutucuk, seçici, adım sayacı, anahtar ve kaydırıcılar adı, rolü, değeri ve kısayoluyla görünür; etkinleştir, artır, azalt eylemleri çalışır. Simgeli düğmelerin de adı var. `tests/a11y.rs` ağacı iki dilde sınar
- [x] Paketlenmiş sürüm, imzalı etiketler
  - [x] AppImage sürümü (v0.7.1 ve v1.0.0, GitHub)
  - [x] Etiketler SSH anahtarıyla imzalanır (`tag.gpgSign`, depo yerel ayarı)
  - Not: GitHub'da "Verified" rozeti için açık anahtar hesaba imza anahtarı olarak eklenmeli; imza yerelde `git tag -v` ile doğrulanır
