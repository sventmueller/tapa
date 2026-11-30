## Pembaruan lebih kecil

Pembaruan kini hanya mengunduh bagian yang berubah alih-alih seluruh image disk, dan image disk itu sendiri sekitar seperempat lebih kecil.

## Lebih cepat

Mengetik di prompt tidak lagi menunggu disk: pelengkapan, riwayat perintah, dan warna perintah disiapkan di latar belakang. Penekanan tombol tetap sampai ke program meskipun program itu sedang membanjiri terminal dengan keluaran, dan keluaran teks biasa kembali secepat sebelum 1.0.10. Beralih tab kini memerlukan lebih sedikit kerja, dan tab agen tidak lagi membangun ulang percakapan pada setiap kata dari jawaban panjang atau setiap baris dari perintah yang sedang berjalan.

## Lebih hemat memori

Semua terminal berbagi satu cache glif berukuran seperempat dari ukuran sebelumnya. Jendela yang tersembunyi dan tertutup mengembalikan memori grafisnya, panel Git baru dibuat saat dibuka, dan jendela dari ruang kerja yang tidak ditampilkan selama 15 menit dilepaskan. Percakapan agen menyimpan lebih sedikit tampilan yang sudah selesai.

## Lebih andal

Program tidak bisa lagi membekukan Tapa atau membuatnya mogok dengan gambar, glif terdaftar, atau model 3D: file dan gambar dimuat di latar belakang dengan batas waktu, dan animasi, glif, serta model tetap dalam batas memori. Ruang kerja disimpan 30 detik setelah ada perubahan, tidak hanya saat Tapa ditutup, dan status tersimpan yang tidak dapat dibaca disisihkan alih-alih ditimpa. File pengaturan agen yang rusak tidak lagi diatur ulang, dan instans Tapa kedua tidak lagi mengambil alih permintaan kata sandi SSH milik instans pertama. Saat suatu bagian Tapa gagal di latar belakang, tab yang terdampak berakhir dengan rapi dan galatnya dicatat di log.
