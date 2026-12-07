## Ejen

- Dalam tab Claude, /mcp membuka paparan MCP dan /config sahaja membuka tetapan, kini setelah Claude Code sendiri menawarkan kedua-duanya; nama panjang dalam tetingkap ejen dibalut ke baris seterusnya dan bukan dipotong.
- Sesi Claude yang disambung semula mengekalkan masa setiap entri, sesi Claude yang dinamakan semula kembali selepas dimulakan semula, dan kegagalan memulakan Claude menunjukkan ralatnya sekali sahaja.
- Tab Codex atau OpenCode yang diundur kembali selepas dimulakan semula dengan ejennya sendiri, dan senarai sesi untuk disambung semula menunjukkan setiap perbualan sekali sahaja.
- Ralat OpenCode muncul sekali sahaja dan tidak lagi menawarkan log masuk ke Claude.

## Editor

- Shift-Tab mengurangkan inden baris yang terlibat sebanyak satu aras dalam satu langkah buat asal, jadi Shift-Tab membuat asal Tab; Enter menambah inden selepas perkataan yang membuka blok, dan perkataan yang menutupnya kembali ke kedalaman permulaannya.
- Menaip pada beberapa kursor dibuat asal seperti menaip pada satu, dan ruang berganda dalam kod tidak lagi menjadi noktah.
- Fail dibuka dengan kursor di permulaan; fail yang tidak boleh dibaca seadanya, seperti fail Latin-1, memberitahu mengapa ia dibuka baca sahaja, dan bar fail yang diubah atau dipadam di luar Tapa mengekalkan butangnya di tepi kanan.
- Apabila menutup dengan perubahan yang belum disimpan dalam satu fail sahaja, soalan itu menamakan fail tersebut dan menawarkan “Simpan”.

## Fail

- Panel Fail memaparkan “Folder tidak ditemui” apabila foldernya dinamakan semula atau dipadam, dan memaparkannya semula sebaik sahaja ia kembali; folder tanpa kebenaran baca memberitahu perkara itu.
- Fail yang dijejaki Git tidak lagi dipaparkan sebagai diabaikan apabila peraturan abaikan meliputinya.
- Klik dua kali mengekalkan fail dalam tabnya sendiri, dan dalam bahasa yang ditulis dari kanan ke kiri anak panah folder menghala ke arah yang betul.

## Terminal, tab dan Git

- Klik pada baris berisi baris tersembunyi bagi blok arahan yang dilipat akan membukanya, dan bar blok arahan tidak lagi menutup arahan.
- Selepas dimulakan semula dengan ruang kerja yang dipulihkan, klik pada bar tab mengenai tab di bawah penuding.
- Selepas pertukaran cabang yang ditolak, panel Git menunjukkan cabang semasa semula.

## Ruang kerja jauh

- Dialog sambungan menyatakan bahawa Git dan program lain projek berjalan pada pelayan sebaik sahaja anda membenarkannya.

## Keselamatan

- JSON dibaca dengan serde_json 1.0.157, yang membetulkan dua kelemahan yang diterbitkan dalam penghuraian input yang tidak dipercayai (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
