## Keamanan

Di ruang kerja yang tidak dipercaya, Git tidak lagi menjalankan program yang disebut dalam pengaturan submodul yang tidak tercantum di `.gitmodules`, dan pengaturan sebuah repositori tidak lagi dapat membuat Tapa membaca data hingga gigabita. Tapa kini membaca file `.git` sebuah repositori persis seperti Git.

## Perbaikan

Mengubah ukuran jendela saat riwayat sedang digulir ke belakang tidak lagi membuat Tapa mogok. Program yang mengirim lebih dari 64 KB ke papan klip tidak lagi meninggalkan bagian yang terpotong di sana; Tapa mengabaikan seluruh permintaan. Masuk ke Codex, atau ke server MCP melalui Codex, kini memberi tahu apakah berhasil, dan daftar server MCP yang terbuka menampilkan keadaan barunya. Jika terjadi masalah saat Tapa menanyakan file yang belum disimpan, jendela tetap terbuka alih-alih tertutup tanpa pertanyaan itu. Kasus langka saat terminal sesaat menampilkan layar yang lebih lama setelah digulir atau diubah ukurannya telah diperbaiki.

## Lebih andal

Kesalahan saat Tapa memproses pesan dari agen tidak lagi mengakhiri sesi Codex atau OpenCode. Kesalahan di latar belakang kini masuk ke log sistem, tempat Console.app menampilkannya, alih-alih hilang. Perubahan di jendela pengaturan diterapkan satu kali, bukan dua kali.
