# Gelombang 1: editor inti

Hasil akhirnya: aplikasi Linux yang bisa membuka `.docx`, menyuntingnya, dan menyimpannya lagi
tanpa kehilangan isi.

## Yang masuk

| Bagian | Isi |
|---|---|
| File | Baru, buka, simpan, simpan sebagai, file terakhir, ekspor PDF, salinan pemulihan |
| Mengetik | Kursor, seleksi, IME, salin-tempel dengan format, undo dan redo, cari dan ganti |
| Huruf | Font, ukuran, tebal, miring, garis bawah, coret, sub dan superskrip, warna, stabilo, hapus format |
| Paragraf | Perataan, indentasi, spasi, tab, poin, nomor, daftar bertingkat |
| Style | Galeri style, menerapkan, mengubah, dan membuat style |
| Gambar dan tabel | Gambar sebaris dan mengambang dasar; tabel dengan garis, arsiran, lebar kolom, gabung sel |
| Halaman | Ukuran, orientasi, margin, page break, header, footer, nomor halaman |
| Tampilan | Ribbon, panel miniatur halaman, zoom, lapisan struktur |
| Tanpa mouse | Navigasi ribbon dengan tombol Alt, dan isi halaman untuk pembaca layar |

Section, kolom, catatan kaki, dan daftar isi yang sudah ada di dalam file **ditampilkan dan
disimpan utuh**, tetapi baru bisa dibuat dan diatur di gelombang 2.

## Yang tidak masuk

Penomoran bab, daftar isi, caption, catatan kaki, sitasi, dan pengaturan section masuk gelombang 2.
Track changes dan komentar, mail merge, grafik, SmartArt, rumus, makro, AI, dan sunting bersamaan
masuk gelombang sesudahnya.

Tombol yang belum berfungsi tidak ditampilkan. Jadi ribbon gelombang 1 hanya punya tab File, Home,
Insert, Layout, dan View, dan lebih lengang daripada maketnya. Seperti di Word, tab tambahan muncul
sendiri selama diperlukan: Header & Footer saat kursor ada di header atau footer, lalu tab untuk
gambar dan tabel saat salah satunya terpilih.

## Tahap

Uji ditulis lebih dulu. Setiap tahap berakhir dengan uji otomatis yang lolos, pemeriksaan kode dan tampilan, commit di `main`, dan tangkapan layar
(kecuali tahap 1).

1. **Fondasi.** Kerangka proyek, CI, dan uji Loro pada dokumen ratusan halaman. Jika Loro terlalu
   lambat atau boros memori, pilihannya ditinjau ulang sebelum lanjut.
2. **Buka dan tampilkan.** `.docx` dibaca, ditata per halaman, dan tampil di jendela dengan ribbon.
3. **Mengetik dan menyimpan.** Kursor, seleksi, IME, undo, salin-tempel, simpan tanpa kehilangan.
4. **Format.** Huruf, paragraf, style, daftar, cari dan ganti.
5. **Gambar, tabel, dan halaman.** Di antaranya: tampilan bernuansa iOS, pemeriksaan besar atas kode
   dan antarmuka, navigasi Alt, dan pembaca layar.
6. **Lapisan struktur dan PDF.**
7. **Ukur dan kemas.** Skor kecocokan dihitung, lalu paket untuk Linux dibuat.

## Syarat lolos

Hasil pengukurannya ada di [hasil-gelombang-1.md](hasil-gelombang-1.md).

| Syarat | Ukuran |
|---|---|
| Simpan ulang tanpa kehilangan isi | 100% file uji (N11) |
| Gagal buka atau macet | 0 file uji (N12) |
| Setiap perintah di ribbon | Punya uji yang menjalankannya dan memeriksa isi `.docx` hasilnya |
| Mengetik di dokumen 200 halaman | Tetap lancar: tanggapan di bawah 50 ms per ketikan |
| Kecocokan halaman dengan Word | **Diukur dan ditulis apa adanya**, belum menjadi syarat |

Kecocokan halaman belum dijadikan syarat karena mesinnya ditulis dari nol, sedangkan LibreOffice
yang sudah matang baru mencapai 80% pada dokumen sungguhan. Setara LibreOffice menjadi syarat
gelombang 2. Kode ukuran (N11, N12) dijelaskan di
[03-aturan-tata-letak-word.md](riset/03-aturan-tata-letak-word.md), bagian B.5.
