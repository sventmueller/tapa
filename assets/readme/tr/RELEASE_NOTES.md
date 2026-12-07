## Ajanlar

- Bir Claude sekmesinde /mcp MCP görünümünü, tek başına /config ise ayarları açar; Claude Code artık ikisini de kendisi sunuyor. Ajan pencerelerindeki uzun adlar kesilmek yerine alt satıra kayar.
- Sürdürülen bir Claude oturumu her girdinin kendi saatini korur, yeniden adlandırılmış bir Claude oturumu yeniden başlatmadan sonra geri gelir ve Claude’un başarısız bir başlatması hatasını yalnızca bir kez gösterir.
- Geri sarılmış bir Codex veya OpenCode sekmesi yeniden başlatmadan sonra kendi ajanıyla geri gelir ve sürdürülecek oturumlar listesi her konuşmayı yalnızca bir kez gösterir.
- OpenCode hatası yalnızca bir kez görünür ve artık Claude’da oturum açmayı önermez.

## Düzenleyici

- Shift-Tab, dokunduğu satırların girintisini tek bir geri alma adımında bir düzey azaltır; böylece Shift-Tab, Tab’i geri alır. Return, blok açan sözcüklerden sonra girinti ekler ve bloğu kapatan sözcükler bloğun başlangıcının derinliğine döner.
- Birden çok imleçte yazma, tek imleçte yazma gibi geri alınır ve koddaki çift boşluk artık noktaya dönüşmez.
- Bir dosya imleç başta olacak şekilde açılır; Latin-1 dosyası gibi olduğu gibi okunamayan bir dosya neden salt okunur açıldığını söyler ve Tapa dışında değiştirilen ya da silinen bir dosyanın çubuğu düğmelerini sağ kenarda tutar.
- Yalnızca tek bir dosyada kaydedilmemiş değişikliklerle kapatırken soru o dosyanın adını verir ve “Kaydet” seçeneğini sunar.

## Dosyalar

- Dosyalar paneli, klasörü yeniden adlandırıldığında veya silindiğinde “Klasör bulunamadı” der ve klasör geri gelir gelmez onu yeniden gösterir; okuma izni olmayan bir klasör bunu belirtir.
- Git’in izlediği dosyalar, bir yoksayma kuralı onları kapsadığında artık yoksayılmış olarak görünmez.
- Çift tıklama bir dosyayı kendi sekmesinde tutar ve sağdan sola yazılan dillerde klasörlerin okları doğru yönü gösterir.

## Terminal, sekmeler ve Git

- Daraltılmış bir komut bloğunun gizli satırlarını gösteren satıra tıklamak bloğu genişletir ve bir komut bloğunun çubuğu artık komutu örtmez.
- Geri yüklenmiş çalışma alanlarıyla yeniden başlatmadan sonra sekme çubuğundaki tıklamalar işaretçinin altındaki sekmeye ulaşır.
- Reddedilen bir dal değişikliğinden sonra Git paneli yeniden geçerli dalı gösterir.

## Uzak çalışma alanları

- Bağlantı penceresi, sen izin verir vermez Git’in ve projenin diğer programlarının sunucuda çalıştığını söyler.

## Güvenlik

- JSON, güvenilmeyen girdinin ayrıştırılmasındaki iki yayımlanmış güvenlik açığını gideren serde_json 1.0.157 ile okunur (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
