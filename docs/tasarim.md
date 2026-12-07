# Pofu nasıl karar verir

Pofu'nun zamanlama kuralları ve dayandıkları bulgular. Aşağıdaki sayılar koddaki varsayılanlardır (`src-tauri/src/engine`). Pofu'nun kendisi bir çalışmayla sınanmadı; amaç, bilinen bulguları makul kurallara çevirmek.

## Gün haritası

Kalkış ve yatış saatin ile 5 soruluk rMEQ anketinden bir gün haritası çıkar.

| Dilim | Kalkıştan sonra | Öne çıkan |
|---|---|---|
| Isınma | 0 – 1,5 sa | Kolay işler |
| Zirve | 2,5 – 5,5 sa | Zor işler |
| Düşüş | 7 – 9 sa | Kolay işler, kart tekrarı |
| İkinci dalga | 9 – 12 sa | Orta işler, kart tekrarı |
| Yavaşlama | yatıştan önceki 2 sa | Kolay işler, kart tekrarı |
| Uyku | | Görev ve kart yok; saati kesin hatırlatıcılar gelir |

Aradaki boşluklar nötr saatlerdir. Zirve, düşüş ve ikinci dalga sabahçıda 30–60 dakika erkene, akşamcıda 1,5–2 saat geçe kayar.

**Cevaplardan öğrenme.** "Başladım" ve "Yaptım" olumlu, "Ertele" ve "Bugün değil" olumsuz sayılır. Her saat dilimi ve zorluk için bir Beta tahmini tutulur; eski kayıtların ağırlığı 30 günde yarıya iner. En az 7 günlük yeterli kayıt birikince zirve en fazla 2 saat kayabilir. Ayarlardan kapatılabilir ve sıfırlanabilir.

## Hangi iş, ne sıklıkta

Her işin puanı **aciliyet × dilim uyumu × bekleme bonusu** ile hesaplanır, öğrenilmiş saat eğilimi sıralamayı ayarlar.

- Aciliyet `1 / (1 + 0,1 × kalan saat)`. Süresi geçen iş 1, tarihsiz iş 0,15 alır.
- Zor işler düşüşte ve yavaşlamada önerilmez; son tarihe 24 saatten az kaldıysa önerilir.
- "Başladım" dediğin iş 90 dakika boyunca tekrar sorulmaz.

| Yoğunluk | İki görev pop-up'ı arası | Tarihsiz iş, günde en fazla |
|---|---|---|
| Israrcı (varsayılan) | 25 dk, son 24 saatte 20 dk | 3 |
| Dengeli | 45 dk | 2 |
| Sakin | 90 dk | 1 |

Sabah planında seçtiğin en fazla 3 iş, gün sonunu son tarih sayar. Bir işi her 3. ertelemende, ilk adımı yazılmamışsa, küçük bir ilk adım yazman önerilir.

## Ne zaman araya girer

- Pencere değiştirdiğin ya da 20 saniye durduğun anı bekler; en fazla 10 dakika bekler. Yazarken araya girmez.
- 5 dakikadan uzun uzaklaştıysan birikenler tek bir "Hoş geldin" özetinde toplanır.
- Tam ekran ve sunum sırasında pop-up açmaz; saati kesin hatırlatıcılar köşe bildirimi olur.
- "1 saat sessiz", "Bugünlük dur" ve haftalık dolu saatlerin her şeyi susturur.

## Ezber

- Zamanlama FSRS-5 ile yapılır (varsayılan ağırlıklar, hedef hatırlama %90).
- Pop-up oturumu 5 karttır. Oturumlar düşüş, ikinci dalga ve yavaşlamada, en az 75 dakika arayla açılır; Israrcı modda 10 kart birikince diğer uyanık saatlerde de açılır.
- Günde en fazla 15 yeni kart tanıtılır (ayarlanabilir).
- "Unuttum" dediğin kartlar, moda göre, en az 10 dakika sonra kısa bir turda yeniden gelir.
- Sınav tarihi verirsen tekrarlar sınav günü hatırlama olasılığı %95 olacak şekilde öne çekilir, yeni kartlar sınavdan 2 gün önce bitecek şekilde yayılır.

## Odak

Varsayılan 25 dakika çalışma ve 5 dakika moladır. Süresiz (serbest) çalışmada 90 dakikada bir mola sorulur. 30 dakikadan uzun duraklatılan oturum kendiliğinden biter.

## Dayanaklar

Kanıt sütunu kaba bir değerlendirmedir.

| Bulgu | Kaynak | Kanıt | Pofu'daki karşılığı |
|---|---|---|---|
| Zihinsel işler kişinin kronotipine uyan saatte daha iyi gider (senkron etkisi) | May, Hasher ve Stoltzfus (1993) | Güçlü | Zor işler kişisel zirveye |
| Öğleden sonra performans düşer | Monk (2005) | Güçlü | Düşüşte zor iş yok |
| Doğal geçiş anındaki kesinti daha az maliyetlidir | Iqbal ve Bailey (2008) | Güçlü | Pencere değişimi ya da duraksama beklenir |
| "X olunca Y yapacağım" planı harekete geçmeyi artırır | Gollwitzer ve Sheeran (2006) | Güçlü | "Ne zaman, nerede?" alanı; pop-up'ta "Planın: …" |
| Yakın alt hedefler motivasyonu artırır | Bandura ve Schunk (1981) | Güçlü | İlk küçük adım |
| Son tarih yaklaştıkça motivasyon artar (Zamansal Motivasyon Teorisi) | Steel ve König (2006) | Teorik | Aciliyet formülü |
| Kendini affetmek sonraki ertelemeyi azaltır | Wohl, Pychyl ve Bennett (2010) | Orta | Suçlamayan dil, ceza yok |
| Alışkanlık oturması zaman alır; tek gün kaçırmak süreci bozmaz | Lally ve ark. (2010) | Orta | Seri cezası yok, esnek haftalık hedef |
| Hatırlamaya çalışmak yeniden okumaktan etkilidir | Roediger ve Karpicke (2006) | Çok güçlü | Soru-cevap kartları, yazarak cevaplama |
