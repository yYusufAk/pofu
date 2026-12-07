# Pofu

[![CI](https://github.com/yYusufAk/pofu/actions/workflows/ci.yml/badge.svg)](https://github.com/yYusufAk/pofu/actions/workflows/ci.yml)

Ertelemeye karşı nazik bir hatırlatıcı. Windows masaüstü uygulaması.

*A gentle anti-procrastination reminder for Windows. It nudges you about your tasks, reminders and flashcards at moments that suit your day. The interface is in Turkish.*

![Bugün ekranı](docs/screenshots/bugun.png)

Klasik yapılacaklar listesi yazdığın işi orada bekletir. Pofu ise işleri uygun bir anda kendisi ekranın ortasına getirir:

- Zor işleri günün en verimli saatlerinde önerir.
- Başka bir pencereye geçtiğin ya da kısa bir mola verdiğin anı bekler.
- Oyun, tam ekran ya da sunum varken pop-up açmaz. Saati kesin hatırlatıcılar o sırada küçük bir Windows bildirimi olarak gelir.

Bir işi ertelersen seni suçlamaz. İşi küçük bir ilk adıma bölmeni önerir.

<p>
  <img src="docs/screenshots/popup-gorev.png" width="380" alt="Görev hatırlatması">
  <img src="docs/screenshots/popup-ezber.png" width="380" alt="Ezber kartı tekrarı">
</p>

## Kurulum

**[Son sürümü indir](https://github.com/yYusufAk/pofu/releases/latest)** (64 bit Windows 10 ya da 11): `x64-setup.exe` ile biten dosyayı indirip çalıştır.

Kurulum dosyası henüz dijital olarak imzalı değil, bu yüzden Windows **"Windows kişisel bilgisayarınızı korudu"** uyarısını gösterir. **Ek bilgi → Yine de çalıştır** ile devam edebilirsin. İndirdiğin dosyayı sürüm sayfasındaki SHA-256 özetiyle karşılaştırabilirsin. **Smart App Control** açık olan Windows 11 bilgisayarlar imzasız programları tamamen engeller; bu bilgisayarlara şimdilik kurulamaz.

## Neler yapıyor

- **Kişisel gün haritası.** Kalkış ve yatış saatin ile 5 soruluk kısa bir kronotip anketine göre günün dilimlere ayrılır: ısınma, zirve, düşüş, ikinci dalga, yavaşlama. Hangi saatlerde neyi yaptığına bakarak bu harita zamanla sana göre ayarlanır.
- **Görev hatırlatmaları.** Her işin bir zorluğu ve isteğe bağlı bir son tarihi olur. Hatırlatmada *Başladım*, *Yaptım* ve *Ertele* seçenekleri var. Başladığında bir odak zamanlayıcısı açılır.
- **Tekrarlayan hatırlatıcılar.** Birkaç türü var:
  - "her 40 dakikada"
  - "hafta içi 09:00 ve 14:00'te"
  - "her ayın son günü"
  - "haftada 3 kez" gibi esnek hedefler
- **Ezber kartları.** Soru-cevap kartları ve cevapsız hatırlatma kartları var. Tekrarları [FSRS](https://github.com/open-spaced-repetition) algoritması zamanlar. Sınav tarihi verirsen tekrarlar sınava göre öne çekilir. Kartlar toplu yapıştırılarak ya da CSV ve Anki metin dosyasından içe aktarılarak eklenebilir.
- **İlerleme.** Haftalık yapılan işler, kartlar ve çalışma süresi gösterilir. Seri tutma ya da ceza yoktur.
- **Hafif çalışır.** Pencere kapalıyken arka planda yalnızca Rust çekirdeği çalışır. Hatırlatma pencereleri sadece gerektiğinde oluşturulur. İlk kurulumdan sonra Windows açılışında kendiliğinden başlar; Ayarlar'dan kapatılabilir.
- **Veriler bilgisayarında kalır.** Her şey `%APPDATA%\com.hadi.app` klasöründeki yerel bir SQLite veritabanında tutulur ve her gün otomatik yedek alınır. Hesap ya da internet gerekmez; uygulama hiçbir yere veri göndermez.

![İlerleme ekranı](docs/screenshots/ilerleme.png)

## Nasıl yapıldı

| Katman | Kullanılanlar |
|---|---|
| Çekirdek | Rust, Tauri 2, SQLite (rusqlite), tokio, Windows API (boşta kalma süresi, öndeki pencere, tam ekran algılama) |
| Arayüz | React 19, TypeScript, Vite, Tailwind CSS 4, Motion, i18next |
| Test | `cargo test` (Rust çekirdeği), Vitest (arayüz) |

Zamanlama, veritabanı ve kart algoritması dahil tüm mantık Rust'ta. Arayüz sadece gösterir ve komut gönderir. Zamanlama kuralları ve dayandıkları bulgular [docs/tasarim.md](docs/tasarim.md) dosyasında.

## Kaynaktan derleme

Gerekenler:

- Windows 10 ya da 11
- [Rust](https://rustup.rs) (stable, MSVC)
- Visual Studio Build Tools, "C++ ile masaüstü geliştirme" iş yüküyle
- [Node.js](https://nodejs.org) 22.22+, 24.15+ ya da 26+
- WebView2 (Windows 11'de hazır gelir)

```
npm install
npm run tauri dev        # geliştirme modu
npx tauri build          # kurulum dosyası: src-tauri/target/release/bundle/nsis
```

Testler:

```
cd src-tauri && cargo test
npm test
```

Arayüzü tarayıcıda sahte verilerle görmek için `npm run dev` çalıştırıp `http://localhost:1420/?demo` adresini açabilirsin.

## Ad hakkında

Uygulamanın ilk adı "Hadi" idi. Mevcut kullanıcıların verisi kaybolmasın diye veri klasörü (`com.hadi.app`), veritabanı dosyası ve yedek biçimi bu eski adla kaldı.

## Kaynaklar

- Kart zamanlaması: [FSRS-5](https://github.com/open-spaced-repetition) formülleri ve varsayılan ağırlıkları.
- Kronotip anketi: kısaltılmış sabahçıllık-akşamcıllık anketi, rMEQ (Adan ve Almirall, 1991).
- Yazı tipleri: [Outfit](https://fonts.google.com/specimen/Outfit) ve [Figtree](https://fonts.google.com/specimen/Figtree) (SIL Open Font License 1.1).

## Lisans

[MIT](LICENSE)
