# Hasil gelombang 2

Diukur pada 26 Desember 2026, pada versi 0.2.0. Rencananya ada di [gelombang-2.md](gelombang-2.md), dan temuan para
peninjau di [pemeriksaan-3.md](pemeriksaan-3.md).

## Syarat lolos

| Syarat | Hasil |
|---|---|
| Kecocokan halaman paling sedikit setara LibreOffice, pada dokumen yang tidak pernah dipakai menyetel | **Lolos.** Jumlah halamannya sama dengan Word pada 93,6% dari 436 dokumen; LibreOffice 88,8% |
| Nomor bab, caption, rujukan silang, dan daftar isi dibandingkan dengan simpanan Word, dan setiap perbedaan dijelaskan | **Lolos, dengan satu catatan.** Semua perbedaan di 1.068 dokumen setelan dijelaskan. Untuk 436 dokumen ujian hanya jumlahnya yang ada, karena isinya tidak dibuka |
| Dokumen Zotero dari Word terbaca, dan sitasi buatan Write dikenali Zotero | **Lolos.** Dicoba dengan Zotero 9.0.6 sungguhan |
| Mengetik di dokumen 200 halaman dengan daftar isi, catatan kaki, dan ejaan menyala: nilai tengah di bawah 50 ms | **Lolos.** Tesis 257 halaman: 16 ms, dan 33 ms bila pembaca layar aktif. Yang paling lambat 34 ms |
| Simpan ulang tanpa kehilangan isi | **Lolos.** 10.453 dari 10.453 dokumen Word yang utuh. Dari 10.573 berkas, 89 ternyata bukan dokumen Word dan 31 memang rusak ([daftarnya](riset/berkas-rusak.txt)) |
| Gagal buka atau macet: 0 | **Lolos.** Tidak ada, juga pada berkas yang sengaja dirusak |
| Setiap perintah di ribbon punya uji | **Lolos.** `crates/write-app/tests/ribbon.rs` gagal bila ada tombol yang belum diuji |

Selain itu, 12.000 rangkaian perintah acak dijalankan pada kode akhir. Setiap kali kursornya tetap terlihat, isi berkas
sama dengan isi jendela, dan "Undo" kembali ke awal.

Kecepatan diukur di mesin virtual dengan 4 inti, tanpa kartu grafis, dan versi teroptimasi. Tabel panjang sembilan halaman
juga di bawah batas pada nilai tengahnya (18 ms, dan 25 ms dengan pembaca layar), tetapi yang paling lambat 50 dan 56 ms.

## Kecocokan halaman dengan Word

Acuannya PDF buatan Word untuk Windows dari `.docx` yang sama, dari kumpulan
[neurotic_docx_bench](https://github.com/jandira-tech/neurotic_docx_bench) (data ODC-By). Isinya dokumen dari web: surat,
formulir, kontrak, laporan, dan peraturan. Berkasnya tidak disertakan di repositori ini. Font yang tidak ada diganti
dengan font sama lebar, untuk Write maupun LibreOffice.

Dokumennya dibagi sebelum tahap 9 dimulai, tanpa irisan: **436 disisihkan sebagai ujian**, dan 1.068 dipakai mencari
aturan yang belum benar. Dari kumpulan ujian hanya angka totalnya yang pernah dilihat, tiga kali: sebelum penyetelan,
sesudahnya, dan pada kode akhir.

### Kumpulan ujian

| Ukuran | Write sebelum tahap 9 | Write 0.2.0 | LibreOffice |
|---|---|---|---|
| Jumlah halaman sama, semua dokumen | 88,3% | **93,6%** | 88,8% |
| Selisih paling banyak satu halaman | 96,6% | **98,4%** | 97,2% |
| Semua baris yang dikenali ada di halaman yang benar | 79,4% | **84,9%** | 73,2% |
| Baris yang isinya sama dan di halaman yang sama | 75,2% | **80,1%** | 70,5% |
| Jumlah halaman sama, 2 halaman atau lebih (297) | 84,2% | **91,6%** | 85,5% |
| Jumlah halaman sama, 10 halaman atau lebih (46) | 60,9% | **78,3%** | 65,2% |

Baris yang patah di tempat yang persis sama hampir tidak berbeda dengan LibreOffice: 83,9% dan 83,6%.

### Kumpulan setelan

| Ukuran | Write 0.2.0 | LibreOffice |
|---|---|---|
| Jumlah halaman sama, semua dokumen (1.068) | 93,7% | 88,0% |
| Jumlah halaman sama, 2 halaman atau lebih (868) | 92,4% | 85,6% |
| Semua baris yang dikenali ada di halaman yang benar | 84,5% | 72,9% |

Angkanya hampir sama dengan kumpulan ujian, jadi penyetelannya tidak hanya menguntungkan dokumen yang dipakai menyetel.

### Kumpulan gelombang 1

| Kumpulan | Gelombang 1 | Sekarang |
|---|---|---|
| 264 dokumen sungguhan dari `docxide-pdf`: jumlah halaman sama | 88,3% | 90,5% |
| 240 uji kecil dari `dolanmiu/docx`: jumlah halaman sama | 76,7% | 80,0% |
| 1.096 uji kecil per aturan dari `docxide-pdf`: jumlah halaman sama | 99,0% | 99,1% |

### Kelemahan angka ini

- Kedua kumpulan berasal dari sumber yang sama. Dokumen dari lingkungan lain, misalnya tesis Indonesia, bisa berbeda.
- 46 dokumen panjang terlalu sedikit untuk angka yang teliti: satu dokumen bernilai dua persen.
- Dokumen yang memakai font yang tidak punya pengganti sama lebar tetap dihitung.

## Field dibandingkan dengan simpanan Word

Word menyimpan hasil terakhir setiap field di berkasnya. Write menghitungnya sendiri, lalu keduanya dibandingkan.

| Yang dihitung | Setelan: sama | Setelan: berbeda | Ujian: sama | Ujian: berbeda |
|---|---|---|---|---|
| Nomor judul yang tertulis di daftar isi | 2.366 | 537 | 334 | 4 |
| Daftar isi yang semua barisnya sama | 37 | 16 | 7 | 12 |
| `REF` (rujukan silang) | 126 | 196 | 9 | 0 |
| `SEQ` (nomor caption) | 46 | 0 | 1 | 0 |
| `STYLEREF` | 51 | 0 | 8 | 0 |

`STYLEREF` di header tidak dibandingkan (778 dan 106), karena hasilnya berbeda di setiap halaman dan Word hanya menyimpan
satu.

Penyebab setiap perbedaan di kumpulan setelan:

- **Empat versi dari satu dokumen** memuat 524 dari 537 nomor judul dan 180 dari 196 rujukan yang berbeda. Hasil simpanan
  di berkasnya sudah diganti teks pengisi. Dua daftar isi yang berbeda juga dari sini.
- **Satu dokumen** (12 judul, 16 rujukan) menyimpan tanda arah tulisan yang tidak terlihat di depan nomornya. Yang tampak
  sama.
- **Daftar isi yang basi di berkasnya:** judul disunting setelah daftarnya dibuat (tiga dokumen, termasuk satu
  nomor judul), daftar diubah dengan tangan (dua), daftar masih milik templatnya (satu), judul-judulnya sudah
  menjadi teks biasa (satu), dan daftar yang belum pernah diisi oleh program pembuatnya (tiga).
- **Daftar yang sengaja dipotong** oleh makro penyusunnya: 43 judul di lampiran tidak ikut (satu dokumen).
- **Nomor bab yang diketik di depan nomor halaman** (dua dokumen) dibaca berbeda oleh alat pembandingnya saja. Di Write
  tampil seperti di Word.

## Zotero

Dicoba dengan Zotero 9.0.6 di komputer yang sama:

- Menyisipkan satu dan dua sumber, membuat daftar pustaka, dan mengganti gaya dari APA ke Chicago dengan catatan kaki.
- Dokumen Word 395 halaman dengan 190 sitasi di catatan akhir terbaca, dan disegarkan tanpa mengubah teksnya.
- Dokumen yang sitasinya dibuat Write tanpa Zotero dikenali seluruhnya. Teks yang ditulis Zotero sama dengan teks Write,
  sampai huruf miringnya.
- Sitasi yang ada terbuka di dialog Zotero dengan sumber yang benar, dan membatalkannya tidak mengubah dokumen.

Percobaan ini menemukan tiga kesalahan yang tidak terlihat dengan tiruan; ketiganya sudah diperbaiki dan punya uji.

## Yang masih berbeda

- Halaman yang ditampilkan Write tetap belum bisa dijadikan rujukan pasti untuk orang yang membuka berkasnya di Word:
  di dokumen panjang, satu dari lima masih berbeda jumlah halamannya.
- Mencari DOI belum pernah dicoba ke doi.org yang sebenarnya, hanya ke tiruannya, karena jaringan tempat Write dibangun
  tidak mengizinkannya.
- Rumus, teks tegak, dan grafik belum ditata seperti di Word.
- Sisanya ada di bagian "Belum" setiap tahap di [pemeriksaan-3.md](pemeriksaan-3.md).
