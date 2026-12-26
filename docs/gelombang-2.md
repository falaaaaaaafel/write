# Gelombang 2: dokumen panjang

Hasil akhirnya: buku, laporan, atau tesis bisa ditulis dari awal sampai siap cetak di Write, dengan
nomor bab, daftar isi, rujukan, catatan kaki, dan daftar pustaka yang mengurus dirinya sendiri.

## Yang masuk

| Bagian | Isi |
|---|---|
| Harian | Format painter, ubah huruf besar-kecil, tanda paragraf (¶), penggaris, garis dan arsiran paragraf, urutkan, seret teks, dialog Font |
| Tampilan | Mode gelap, ukuran huruf dari pengaturan desktop |
| Section | Pemisah section, kolom, orientasi per section, nomor halaman per section, Link to Previous, catatan kaki per section |
| Bab | Penomoran bertingkat yang menempel pada style Heading, dan daftar judul di panel kiri untuk berpindah dan memindah bab |
| Rujukan | Daftar isi, caption, daftar gambar dan tabel, rujukan silang, bookmark |
| Catatan | Catatan kaki dan catatan akhir: membuat, menyunting di tempatnya, menukar jenis, mengatur nomor dan garis pemisah |
| Sitasi | Zotero, sumber dari BibTeX, RIS, dan DOI, gaya CSL, daftar pustaka |
| Indeks | Menandai istilah dan membuat indeks; menandai rujukan hukum dan membuat daftarnya |
| Ejaan | Garis merah, saran, kamus pribadi; Indonesia dan Inggris disertakan |

Track changes dan komentar, mail merge, grafik, SmartArt, rumus, makro, AI, dan sunting bersamaan
tetap di gelombang sesudahnya.

## Aturan yang berlaku di semua bagian

- **Yang dihitung selalu segar.** Di Word, daftar isi dan rujukan basi sampai F9 ditekan. Di Write,
  semuanya diperbarui sendiri setelah dokumen disunting. Field yang dikunci tidak disentuh, dan
  membuka lalu menyimpan tanpa menyunting tidak mengubah apa pun.
- **Yang tidak dikenali dibiarkan.** Field yang belum bisa dihitung Write tetap menampilkan hasil
  terakhirnya, dan tidak pernah ditimpa.
- Isi yang dibuat Write memakai bentuk yang sama dengan buatan Word, supaya Word bisa meneruskannya.

## Sitasi

- Disimpan sebagai field Zotero (`ADDIN ZOTERO_ITEM CSL_CITATION`), lengkap dengan data sumbernya di
  dalam dokumen. Orang yang memakai Word dengan plugin Zotero bisa langsung meneruskannya.
- Bila Zotero terbuka, Write memakai jendela sitasi Zotero yang asli, lewat antarmuka yang disediakan
  Zotero untuk program lain (`/connector/document/execCommand` di port 23119 komputer sendiri). Tidak
  ada plugin yang perlu dipasang.
- Tanpa Zotero, Write memakai daftar sumbernya sendiri dari BibTeX, RIS, DOI, atau ketikan, dan
  menyusun teksnya dengan gaya CSL yang disertakan.
- Mencari DOI adalah satu-satunya hal yang menghubungi internet. Itu terjadi hanya ketika tombolnya
  ditekan, dan yang dikirim hanya nomor DOI-nya.
- Sitasi bawaan Word (`CITATION`) dan Mendeley ditampilkan dan disimpan utuh.

## Tahap

Cara kerjanya sama dengan gelombang 1: uji lebih dulu, dua peninjau terpisah, lalu commit di `main`
dan tangkapan layar.

1. **Harian dan mode gelap.** Selesai; hasil pemeriksaannya di `pemeriksaan-3.md`.
2. **Section dan kolom.** Selesai; hasil pemeriksaannya di `pemeriksaan-3.md`.
3. **Bab.** Selesai; hasil pemeriksaannya di `pemeriksaan-3.md`.
4. **Field dan rujukan.** Selesai; hasil pemeriksaannya di `pemeriksaan-3.md`.
5. **Catatan kaki dan catatan akhir.** Selesai; hasil pemeriksaannya di `pemeriksaan-3.md`.
6. **Sitasi dan daftar pustaka.** Selesai; hasil pemeriksaannya di `pemeriksaan-3.md`.
7. **Indeks dan rujukan hukum.** Selesai; hasil pemeriksaannya di `pemeriksaan-3.md`.
8. **Ejaan.** Selesai; hasil pemeriksaannya di `pemeriksaan-3.md`.
9. **Ukur dan kemas.** Selesai; hasil pemeriksaannya di `pemeriksaan-3.md`, dan ukurannya di
   [hasil-gelombang-2.md](hasil-gelombang-2.md).

## Syarat lolos

| Syarat | Ukuran |
|---|---|
| Semua syarat gelombang 1 | Tetap terpenuhi |
| Kecocokan halaman dengan Word | Paling sedikit setara LibreOffice, **pada dokumen yang tidak pernah dipakai menyetel** |
| Nomor bab, caption, rujukan silang, dan daftar isi | Hasil hitungan Write dibandingkan dengan hasil yang disimpan Word di dokumen nyata. Setiap perbedaan dijelaskan |
| Sitasi | Dokumen buatan Zotero di Word terbaca, dan sitasi buatan Write dikenali Zotero |
| Mengetik di dokumen 200 halaman dengan daftar isi, catatan kaki, dan ejaan menyala | Nilai tengah di bawah 50 ms per ketikan |

Dokumen untuk syarat kedua dikumpulkan dan disisihkan sebelum tahap 9, dan baru dibuka saat mengukur.
