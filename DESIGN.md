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
| Hareket: yalnız üzerine gelme geçişleri ve çubuk dolumları (120–200 ms) | Gerçek zamanlı haritada başka animasyon dikkat dağıtır. |
| Uzun tire (—) yok | Metinde virgül, iki nokta, nokta. |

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

`genel.png`, `dag.png` ve `yakin.png` üretir (bütün harita, dağ kütlesi, yakın plan).
