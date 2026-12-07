## Agen

- Di tab Claude, /mcp membuka tampilan MCP dan /config saja membuka pengaturan, kini setelah Claude Code sendiri menyediakan keduanya; nama panjang di jendela agen dibungkus ke baris berikutnya alih-alih dipotong.
- Sesi Claude yang dilanjutkan mempertahankan waktu masing-masing entri, sesi Claude yang diganti namanya kembali setelah dimulai ulang, dan kegagalan memulai Claude menampilkan kesalahannya sekali saja.
- Tab Codex atau OpenCode yang diputar mundur kembali setelah dimulai ulang dengan agennya sendiri, dan daftar sesi untuk dilanjutkan menampilkan setiap percakapan sekali saja.
- Kesalahan OpenCode muncul sekali saja dan tidak lagi menawarkan masuk ke Claude.

## Editor

- Shift-Tab mengurangi indentasi baris yang terkena satu tingkat dalam satu langkah urungkan, sehingga Shift-Tab mengurungkan Tab; Enter menambah indentasi setelah kata yang membuka blok, dan kata yang menutupnya kembali ke kedalaman awal blok.
- Mengetik di beberapa kursor diurungkan seperti mengetik di satu kursor, dan spasi ganda di kode tidak lagi berubah menjadi titik.
- File dibuka dengan kursor di awal; file yang tidak dapat dibaca apa adanya, misalnya file Latin-1, memberi tahu mengapa file dibuka hanya-baca, dan bilah file yang diubah atau dihapus di luar Tapa mempertahankan tombolnya di tepi kanan.
- Saat menutup dengan perubahan yang belum disimpan di satu file saja, pertanyaannya menyebut file itu dan menawarkan “Simpan”.

## File

- Panel File menampilkan “Folder tidak ditemukan” saat foldernya diganti nama atau dihapus, dan menampilkannya lagi begitu folder itu kembali; folder tanpa izin baca memberi tahu hal itu.
- File yang dilacak Git tidak lagi tampil sebagai diabaikan saat aturan pengabaian mencakupnya.
- Klik ganda mempertahankan file di tabnya sendiri, dan dalam bahasa yang ditulis dari kanan ke kiri panah folder menunjuk ke arah yang benar.

## Terminal, tab, dan Git

- Klik pada baris berisi baris tersembunyi dari blok perintah yang diciutkan akan membentangkannya, dan bilah blok perintah tidak lagi menutupi perintah.
- Setelah dimulai ulang dengan ruang kerja yang dipulihkan, klik pada bilah tab mengenai tab di bawah penunjuk.
- Setelah perpindahan cabang yang ditolak, panel Git kembali menampilkan cabang saat ini.

## Ruang kerja jarak jauh

- Dialog koneksi menyebutkan bahwa Git dan program lain proyek berjalan di server begitu kamu mengizinkannya.

## Keamanan

- JSON dibaca dengan serde_json 1.0.157, yang memperbaiki dua kerentanan yang dipublikasikan dalam penguraian masukan tak tepercaya (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
