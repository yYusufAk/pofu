Pofu, ertelemeye karşı nazik bir Windows hatırlatıcısı. Arayüz Türkçe.

## Kurulum

1. Aşağıdan `x64-setup.exe` ile biten dosyayı indirip çalıştır.
2. Kurulum dosyası henüz dijital olarak imzalı değil. Windows bu yüzden "Windows kişisel bilgisayarınızı korudu" benzeri bir uyarı gösterir; **Ek bilgi → Yine de çalıştır** ile devam edebilirsin.
3. **Smart App Control** açık olan Windows 11 bilgisayarlar imzasız programları tamamen engeller; bu bilgisayarlara şimdilik kurulamaz.

- 64 bit Windows 10 ya da 11. WebView2 yoksa kurulum sırasında indirilir.
- İlk kurulumdan sonra Windows açılışında kendiliğinden başlar; Ayarlar'dan kapatılabilir.
- Verilerin yalnızca bilgisayarında tutulur (`%APPDATA%\io.github.yyusufak.pofu`).

**0.2.0 kurduysan:** veri klasörü değişti ve eski veriler kendiliğinden taşınmaz. Taşımak için Pofu'dan çık, yeni klasördeki `pofu.db*` dosyalarını sil, sonra `%APPDATA%\com.hadi.app` içindeki `hadi.db`, `hadi.db-wal` ve `hadi.db-shm` dosyalarını yeni klasöre `pofu.db`, `pofu.db-wal` ve `pofu.db-shm` adlarıyla kopyala.

Bu dosya, kaynak koddan GitHub Actions üzerinde derlendi (`.github/workflows/release.yml`).

## Dosyayı doğrulama

PowerShell'de `Get-FileHash .\<indirdiğin dosya>` çıktısı aşağıdaki özetle aynı olmalı.
