# Pbattle tasarım yönü: "Harekât masasında pafta"

Arayüz işi önce bu dosyayı okur, sonra aşağıdaki süzgeci uygular.

> Yön, proje sahibinin verdiği serbestlikle Asya (yapay zekâ) tarafından yazıldı. Yapay zekânın
> kendi zevki varsayılan "AI slop"a kayabilir; sahip bu dosyayı değiştirdiğinde onun sözü geçer.

**Okuma:** Tek ekranlı, gerçek zamanlı bölge savaşı. Oyuncu bir komutan; ekran, masaya serilmiş
topografik bir askerî harita (pafta) ve kenarlarına iliştirilmiş düz, mürekkep renkli fişlerdir.
Harita bilgidir, arayüz onun önüne geçmez.

## Kararlar

| Karar | Gerekçe |
| :--- | :--- |
| Harita bir topografik pafta: adaçayı ova, toprak rengi yayla, taş grisi dağ, açık karlı zirve | Arazi artık kuralı belirliyor (yokuş, geçit, zirve); renk kuşağı onu ilk bakışta söylemeli. |
| Kabartma gölgesi kuzeybatıdan, ülke renginin üstüne de çarpılır | Bir ülkenin içindeki dağ da okunmalı; düz renk dolgu araziyi siler. |
| Eş yükselti çizgileri yalnız yakınlaşınca (≥ 3 px/kare) | Uzaktan gürültü olur; yakında cephe kararı için gerekir. |
| Zirve: açık kaya üstüne yamaç taraması | Koyu dolgu göl ya da delik gibi okunuyordu. |
| Oyuncu paletinde gri yok | Gri ülke dağ kuşağıyla karışıyordu. |
| Renk körü paleti: Okabe-Ito'nun yedi rengi, sonra Tol "muted" ve "light"; ayarlardan | Kırmızı-yeşil körlüğünde ilk oyuncular birbirinden ayrılır; yine gri ve siyah yok. |
| Arayüz ölçeği sistem ölçeğinin üstüne çarpılır (%85-%150) | Harita fiziksel pikselde çizilir; yalnız paneller ve yazı büyür. |
| Destek düğmesi menüde harita alanının sağ altında, pirinç çerçeveli düz kart ve kahve fincanı çizgisi | Göze çarpmalı ama birincil eylemle (turuncu "Savaşa başla") yarışmamalı; sol paneldeki listeyi de itmemeli. |
| Tekrar izlenirken komuta paneli gizli, üst çubukta "Tekrar izleniyor" | Basılamayan düğme göstermemek; durum tek yerde söylenir. |
| Paneller düz, opak `#12161a`, 1 px kıl çizgi; gölge, gradyan, ışıma yok | Fiş kâğıdı düzdür; hiyerarşi çizgi ve aralıkla kurulur. |
| Tek sinyal rengi: kırmızı turuncu `#e8572a` | Seçili durum, birincil eylem, hedef nişangâhı. Ekranın %5'inden azında. |
| Etiketler cümle düzeninde, harf aralıksız, gövde yazısıyla 12 px | Aralıklı büyük harf etiket makine işinin en tanıdık izi. |
| Büyük harf yalnız kelime işaretinde (`PBATTLE`) | Kelime işareti bir logodur, etiket değil. |
| Klavye kısayolu ince çerçeveli tuş kutusunda (`Key`) | Tuş bir nesnedir; düz metin "Q / E" okunmuyordu. |
| Kartlarda üst başlık ("kicker") yok; başlık kendini söyler | Başlığın üstündeki küçük renkli etiket şablon izidir. |
| Bildirimde yan renk şeridi yok, doğma şeridi tam dolgu değil | Kalın renk şeridi ve büyük vurgu alanı vurgu bütçesini harcar. |
| Harita işaretleri iki aile: yapılar açık konturlu, stratejik noktalar koyu konturlu | Oyuncunun kurdukları ile haritanın kendi yerleri ilk bakışta ayrılır. |
| Stratejik nokta simgeleri harita lejantından: çapraz çekiç (maden), yıldız tabya (kale), noktalı daire (kasaba) | Kartografyada yerleşik işaretler; süs ikonu değil. |
| Saf beyaz/siyah yok; işaret renkleri `#f2ede2` / `#15191d` | Mürekkep ve kâğıt tonları. |
| Hareket yalnız bilgi taşıdığında: fetih parıltısı (~0,7 sn), saldırı okları, stratejik nokta el değiştirme halkası, süzülen kamera, pencere solması (140 ms) | Sahibin isteğiyle (9 Aralık 2026) genişledi. Süs animasyonu yok; her hareket "nerede ne oluyor" sorusuna cevap. Ayarlardan Kapalı / Sade / Tam. |
| Saldırı okları: kendi saldırın açık kâğıt rengi, sana gelen saldırı sinyal rengi; ikisi de koyu alt çizgili | Tek sinyal rengi tehdide ayrılır; koyu alt çizgi her ülke renginin üstünde okunur. |
| Oklar cephe kesimlerine konur (ekranda ~120 px'lik hücre), her biri o kesimin ilerleme yönünde; 32 px | Tek ok cephenin ortalamasına konunca tarafsız yayılmada ülkenin ortasına düşüyordu. |
| "Saldırı altında" değeri sinyal renginde | Tehdit vurgu bütçesinin harcanacağı an. |
| Orta noktalı meta dizisi yok ("3 · 1 · 1"): her sayı kendi etiketiyle, liste virgülle, sahip parantezle | Hallmark 63; okuyan hangi sayının ne olduğunu sıradan çıkarmak zorunda kalmamalı. |
| Plan önizlemesi: koridor çizgisi, hedef dairesi, sonuç kutusu; olmazsa sinyal renginde | Tıklamadan önce bedeli ve sonucu söyler; uydurma sayı değil, provanın sonucu. |
| Yardımda tuşlar tuş kutusunda, fare eylemi düz yazıyla | Tuş bir nesnedir; "Q · E" düz metni okunmuyordu. |
| Uzun tire (—) yok | Metinde virgül, iki nokta, nokta. |
| Nehir: dönüşlerde çeyrek yay, kanalın dışında ince koyu kıyı | Dörtlü komşulukla çizilen nehir basamak gibi görünür; kıyı çizgisi mavi ülkenin içinde de kanalı ayırır. |
| Ayarlar tek pencere, dört sekme; satırda solda ad ve kısa açıklama, sağda denetim | Oyun ekranından da açılır; ne değiştiğini satır kendisi söyler. |
| Anahtar düz çerçeveli, kayan kare düğmeli; kaydırıcı ince çizgi ve dik tutamak | Saldırı gücü kaydırıcısıyla aynı dil; yuvarlak "iOS" anahtarı değil. |
| Diplomasi kartı gemi kartının yerinde (sol alt), aynı fiş dili; sağ tık, `I` ya da liderler satırıyla açılır | Haritadaki ulusa dokunarak konuşulur; ayrı bir menü ekranı oyunu böler. |
| Tutum çubuğu ortadan iki yana: dost yeşil, düşman uyarı sarısı | Sinyal rengi tehdide ayrılmış; kötü bakış tehdit değil, uyarıdır. |
| Gelen teklif üst ortada, açık kıl çizgili, birincil eylem "Kabul" | Cevap süresi olan tek karar; doğma şeridiyle aynı yer, ama tam dolgu değil. |
| İttifakı bozmak iki adımlı: önce bedel yazısı, sonra "Eminim" | Geri alınamayan, herkesin tutumunu düşüren tek eylem. |
| Liderlerde müttefik ve hain adın yanında küçük sözcükle, renk değiştirmeden | Ülke rengi kimliktir; durumu sözcük söyler. |
| Ticaret gemisi yuvarlak karınlı, koyu konturlu, taşımadan küçük | Askerî gemiler açık konturlu; yük gemisi ilk bakışta "silahsız" okunur. |
| Altın değerinin yanında saniyelik gelir, üstüne gelince kalem kalem döküm | Ekonomi kararı (liman mı, ticaret mi) gelirin nereden geldiğini bilmeyi ister. |

## Yazı

- Barlow Condensed SemiBold: başlık, düğme, harita etiketi.
- Barlow Regular/Medium: gövde, değer, etiket.
- En küçük işlevsel yazı 11 px (tuş kutusu), etiket 12 px, gövde 13–14 px.

## Süzgeç

Yeni arayüz işi bittiğinde şu kaynakların oyun ekranına uyan kurallarıyla taranır:

- [Nutlope/hallmark](https://github.com/Nutlope/hallmark), `references/gates.md`: özellikle 2a/29
  (mor-mavi gradyan, ışıma), 3 (kart izleri, yan şerit), 4 (kart içinde kart), 7a/22 (saf siyah-beyaz,
  renksiz griler), 23 (vurgu bütçesi), 54 (üst etiket), 67 (aralıklı büyük harf etiket), 75 (küçük yazı).
- [miqdadbadjuber/anti-slop](https://github.com/miqdadbadjuber/anti-slop): genel kural süzgeci.
- [Leonxlnx/taste-skill](https://github.com/Leonxlnx/taste-skill): yön belirleme ve son göz kontrolü.

Web sayfası kuralları (hero, bölüm aralığı, `vh`) oyun ekranına uygulanmaz.

## Görsel doğrulama

Harita gölgelendiricisi pencere açmadan görülebilir:

```bash
cargo run --release -p pbattle-render --example snapshot -- target/snap 2026 900
```

`genel.png`, `dag.png`, `yakin.png`, `nehir.png`, `nehir-yakin.png` ve `cephe.png`
üretir (bütün harita, dağ kütlesi, yakın plan, nehir, en son alınan karede fetih
parıltısı).

Arayüz de pencere açmadan, Slint'in yazılım çizicisiyle çizilebilir (harita
olmadan):

```bash
cargo run -p pbattle-app --example ui_snapshot -- target/ui
```

Ana menüyü, ayarlar penceresinin dört sekmesini, yardım penceresini ve örnek
verilerle oyun ekranını (bölge ve hücum önizlemesi) PNG olarak yazar. Oyun ekranının
arka planı varsa `target/snap/yakin.png`'dir; önce harita anlık görüntüsünü üretin.

Son anti-slop geçişi (9 Aralık 2026): Hallmark `gates.md`, anti-slop `antislop.md`
ve taste-skill `SKILL.md` ile oyun ekranı, menü, ayarlar ve yardım tarandı.
