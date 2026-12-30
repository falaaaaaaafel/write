# Gelombang 3: kanan-ke-kiri

Hasil akhirnya: ayat, hadis, dan istilah Arab bisa dikutip di dokumen berbahasa Indonesia, dan
dokumen yang seluruhnya berbahasa Arab, Persia, Urdu, Jawi, atau Ibrani bisa ditulis sampai siap cetak.

## Yang masuk

| Bagian | Isi |
|---|---|
| Aksara | Arab (termasuk Persia, Urdu, Jawi, Pegon), Ibrani, Thaana, Suryani |
| Font | Sekitar 5 MB di dalam paket, 14 MB setelah dipasang: pengganti font Word yang selebar aslinya, naskah, nastaliq, dan khat mushaf |
| Mengetik | Arah paragraf otomatis di paragraf kosong, tombol dan pintasan arah, kursor, pilihan, ukuran dan font untuk aksara ini |
| Kutipan | Sisipkan ayat Al-Qur'an dengan beberapa pilihan khat, dan huruf transliterasi (ḥ ṣ ḍ ṭ ẓ ā ī ū ʿ) |
| Dokumen penuh | Section, kolom, tabel, daftar, nomor bab, daftar isi, catatan kaki, dan penggaris dari kanan |
| Khas Arab di Word | Rata dengan pemanjangan huruf (kashida), bentuk angka, warna harakat, tanggal Hijriah, nomor abjad |
| Ejaan | Arab, Persia, dan Ibrani, bila ukurannya layak |

## Aturan yang berlaku di semua bagian

- **Kutipan dulu, lalu dokumen penuh.** Yang pertama menunggu bukan alasan menunda yang kedua.
- **Nama font di berkas tidak pernah diganti.** Font Microsoft tidak boleh disertakan, jadi teksnya
  digambar dengan pengganti yang selebar aslinya bila ada.
- **Arah hanya berubah sendiri di paragraf kosong.** Huruf pertama yang diketik menentukannya, dan satu
  Undo mengembalikannya. Paragraf yang sudah berisi, dan paragraf yang arahnya dipilih orang, tidak pernah
  berubah sendiri.
- **Ayat disalin utuh**, tidak pernah disunting oleh Write, dan bekerja tanpa internet. Terjemahan tidak
  disertakan.
- Kamus yang terlalu banyak menandai kata yang benar tidak dinyalakan.

## Font

| Dipakai untuk | Font |
|---|---|
| Arial, Times New Roman, Calibri, Courier New | Arimo, Tinos, Celeborn, dan Curunir dari Compatifont, hanya huruf kanan-ke-kiri, selebar aslinya |
| Tahoma, Segoe UI | Tulkas dan Sindar CF, yang sudah disertakan sejak 0.2.0 |
| Naskah dan kitab | Amiri, Scheherazade New, Noto Naskh Arabic, Noto Sans Arabic |
| Mushaf | DigitalKhatt New Madina (khat mushaf Madinah), Amiri Quran |
| Urdu | Noto Nastaliq Urdu |
| Ibrani | David Libre, Frank Ruhl Libre |
| Thaana dan Suryani | Noto Sans Thaana, Noto Sans Syriac |

Berkasnya dibuat dari sumber pembuatnya oleh `tools/rtl_fonts.py`. Font mushaf dari King Fahd Complex
tidak disertakan, karena ketentuannya melarang penyalinan. Font LPMQ Isep Misbah tidak
disertakan, karena ketentuan pemakaiannya tidak ditemukan.

## Tahap

Cara kerjanya sama dengan gelombang 2: uji lebih dulu, dua peninjau terpisah, lalu commit di `main` dan
tangkapan layar. Hasil pemeriksaannya di `pemeriksaan-4.md`.

1. **Font dan sambungan huruf.** Selesai.
2. **Mengetik dan menyunting.** Selesai.
3. **Kutipan.** Selesai.
4. **Dokumen penuh.** Sedang dikerjakan; berhenti sementara pada 30 Desember 2026.
   - Sudah ditulis dan diuji: arah section, ruang jilid kiri/kanan/atas, penggaris, dialog Page Setup dan
     Columns, gambar kecil halaman, dan susunan banyak halaman dari kanan. Belum diperiksa: tampilan di layar,
     dua peninjau, dan perbandingan dengan LibreOffice.
   - Berikutnya, tabel dari kanan: tombol arah, tabel baru di paragraf Arab, dan letaknya. Kesalahan yang sudah
     diketahui: pada tabel `bidiVisual`, `w:jc="right"` harus berada di kiri, sedangkan Write menaruhnya di kanan.
   - Sesudah itu: daftar, nomor bab, daftar isi, dan indeks; lalu catatan kaki, header, sitasi, dan satu tombol
     arah untuk seluruh dokumen.
5. **Khas Arab di Word.**
6. **Ejaan.**
7. **Ukur, coba di komputer sungguhan, kemas, dan rilis 0.3.0.**

## Syarat lolos

| Syarat | Ukuran |
|---|---|
| Semua syarat gelombang 1 dan 2 | Tetap terpenuhi |
| Setiap aturan kanan-ke-kiri | Punya uji otomatis terhadap spesifikasi `.docx` atau standar Unicode |
| Tata letak | Dibandingkan dengan LibreOffice pada sekitar 100 dokumen Arab dan Ibrani |
| Layar dan keyboard Arab sungguhan | Dicoba di komputer pemilik proyek pada setiap tahap yang terlihat |

Tidak ada PDF buatan Word dari dokumen kanan-ke-kiri di korpus. Karena itu hasil gelombang ini tidak
menyebut kecocokan dengan Word; yang diukur adalah kecocokan dengan aturan tertulis dan dengan LibreOffice.
