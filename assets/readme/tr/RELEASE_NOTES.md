## Güvenlik

Güvenilmeyen bir çalışma alanında Git artık `.gitmodules` dosyasında listelenmeyen bir alt modülün ayarlarında adı geçen bir programı çalıştırmıyor ve bir deponun ayarları artık Tapa’ya gigabaytlarca veri okutamıyor. Tapa artık bir deponun `.git` dosyalarını tam olarak Git gibi okuyor.

## Düzeltmeler

Geçmişte geriye kaydırılmışken bir pencereyi yeniden boyutlandırmak artık Tapa’nın çökmesine neden olmuyor. Panoya 64 KB’tan fazla veri gönderen bir program artık orada kesilmiş bir parça bırakmıyor; Tapa isteğin tamamını yok sayıyor. Codex’te veya Codex üzerinden bir MCP sunucusunda oturum açmak artık başarılı olup olmadığını bildiriyor ve açık bir MCP sunucuları listesi yeni durumu gösteriyor. Tapa kaydedilmemiş dosyaları sorarken bir sorun çıkarsa pencere soru sorulmadan kapanmak yerine açık kalıyor. Terminalin kaydırma veya yeniden boyutlandırmadan sonra kısa bir süre daha eski bir ekran gösterdiği nadir bir durum düzeltildi.

## Daha güvenilir

Tapa bir ajanın mesajını işlerken oluşan bir hata artık Codex veya OpenCode oturumunu sonlandırmıyor. Arka plandaki hatalar artık kaybolmak yerine sistem günlüğüne yazılıyor ve Console.app bunları gösteriyor. Ayarlar penceresindeki bir değişiklik iki kez yerine bir kez uygulanıyor.
