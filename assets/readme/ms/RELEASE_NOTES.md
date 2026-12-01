## Keselamatan

Dalam ruang kerja yang tidak dipercayai, Git tidak lagi menjalankan program yang dinamakan dalam seting submodul yang tidak disenaraikan oleh `.gitmodules`, dan seting sesebuah repositori tidak lagi boleh menyebabkan Tapa membaca data sebanyak gigabait. Tapa kini membaca fail `.git` sesebuah repositori tepat seperti Git.

## Pembetulan

Mengubah saiz tetingkap semasa sejarah ditatal ke belakang tidak lagi menyebabkan Tapa ranap. Program yang menghantar lebih daripada 64 KB ke papan keratan tidak lagi meninggalkan bahagian yang terpotong di sana; Tapa mengabaikan keseluruhan permintaan. Log masuk ke Codex, atau ke pelayan MCP melalui Codex, kini memberitahu sama ada ia berjaya, dan senarai pelayan MCP yang terbuka menunjukkan keadaan baharu. Jika sesuatu tidak kena semasa Tapa bertanya tentang fail yang belum disimpan, tetingkap kekal terbuka dan bukannya ditutup tanpa soalan itu. Kes jarang apabila terminal sebentar menunjukkan skrin yang lebih lama selepas menatal atau mengubah saiz telah dibetulkan.

## Lebih boleh dipercayai

Ralat semasa Tapa mengendalikan mesej daripada ejen tidak lagi menamatkan sesi Codex atau OpenCode. Ralat di latar belakang kini dihantar ke log sistem, tempat Console.app memaparkannya, dan bukannya hilang. Perubahan dalam tetingkap seting digunakan sekali sahaja, bukan dua kali.
