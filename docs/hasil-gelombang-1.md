# Hasil gelombang 1

Diukur pada 24 Desember 2026, sesudah tahap 7. Rencananya ada di [gelombang-1.md](gelombang-1.md).

## Syarat lolos

| Syarat | Hasil |
|---|---|
| Simpan ulang tanpa kehilangan isi: 100% file uji | **Lolos.** 10.453 dari 10.453 dokumen Word yang utuh. Dari 10.573 berkas, 89 ternyata bukan dokumen Word dan 31 memang rusak ([daftarnya](riset/berkas-rusak.txt)) |
| Gagal buka atau macet: 0 | **Lolos.** Tidak ada, juga saat ke-10.453 dokumen itu diekspor ke PDF |
| Setiap perintah di ribbon punya uji yang menjalankannya dan memeriksa `.docx` hasilnya | **Lolos.** `crates/write-app/tests/ribbon.rs` gagal bila ada tombol yang belum diuji |
| Mengetik di dokumen 200 halaman: di bawah 50 ms per ketikan | **Lolos.** Nilai tengahnya 15 sampai 19 ms pada 248 halaman, dan 32 sampai 40 ms bila pembaca layar aktif. Yang paling lambat 63 ms |
| Kecocokan halaman dengan Word: diukur dan ditulis apa adanya | Di bawah ini |

Kecepatan diukur di mesin virtual dengan 4 inti dan versi teroptimasi. Nilai tengahnya dari 45 ketikan.

## Kecocokan dengan Word

Acuannya PDF buatan Word sendiri untuk `.docx` yang sama. Write menata dokumennya tanpa pernah melihat PDF itu saat berjalan. LibreOffice diukur dengan cara dan font pengganti yang sama.

### Dokumen sungguhan

264 dokumen dari `docxide-pdf`: formulir, laporan, kontrak, dan tesis dalam banyak bahasa.

| Kode | Ukuran | Write | LibreOffice |
|---|---|---|---|
| | Jumlah halaman sama, semua dokumen | **88,3%** | 82,2% |
| N1 | Jumlah halaman sama, font tertutup | **91,1%** | 90,6% |
| N2 | N1, dua halaman atau lebih | **89,3%** | 87,1% |
| N3 | Selisih paling banyak satu halaman | 98,4% | 98,4% |
| N5 | Semua paragraf di halaman yang benar, dua halaman atau lebih | **66,7%** | 55,6% |
| N6 | Baris berisi teks yang sama | **89,9%** | 88,9% |
| | Jumlah halaman sama, sepuluh halaman atau lebih | **80,4%** | 63,0% |

Selisih N1, N2, dan N6 terlalu kecil untuk berarti. Yang berarti adalah semua dokumen, N5, dan dokumen panjang.

**Kelemahan angka ini:** dokumen-dokumen itu juga dipakai mencari aturan Word selama pengerjaan, jadi hasilnya lebih bagus daripada untuk dokumen yang belum pernah dilihat. Dokumen yang disisihkan sejak awal, seperti yang disarankan riset, tidak ada.

### Dokumen yang tidak dipakai menyetel

240 uji kecil dari `dolanmiu/docx`, dengan PDF dari Word 16 di Mac. PDF-nya baru dibuka untuk pengukuran ini. Sebagian aturannya memang diambil dari catatan repositori itu, jadi kumpulan ini pun tidak sepenuhnya asing.

| Ukuran | Write | LibreOffice |
|---|---|---|
| Jumlah halaman sama | **76,7%** | 58,8% |
| Dua halaman atau lebih | **73,0%** | |

### Uji kecil per aturan

1.096 dari `docxide-pdf`, dipakai selama pengerjaan: jumlah halaman sama pada **99,0%**.

### Yang masih berbeda

Sebagian besar selisih berasal dari rumus, teks tegak, huruf Asia Timur dan Arab, `altChunk`, dan font yang penggantinya tidak sama lebar. Daftar lengkapnya di [pemeriksaan 2](pemeriksaan-2.md), bagian "Belum".

Di dokumen panjang, satu baris yang meleset menggeser semua halaman sesudahnya. Karena itu halaman yang ditampilkan Write belum bisa dijadikan rujukan nomor halaman untuk orang yang membuka berkasnya di Word.
