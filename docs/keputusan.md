# Keputusan produk

Diputuskan pemilik proyek satu per satu pada 23 Desember 2026. Ubah hanya jika ada bukti baru
yang mematahkannya, dan catat alasannya di sini.

| Hal | Keputusan |
|---|---|
| Nama | Write. Perintah dan paket memakai `write-app`, karena `write` sudah dipakai perintah Linux dan sebuah crate |
| Arti "semua fitur Word" | Semua fitur didaftar dan dikerjakan per gelombang. Sebuah fitur selesai hanya jika lolos uji otomatis. Tombol yang belum berfungsi tidak ditampilkan |
| Fitur milik layanan Microsoft | Dibuat padanannya, bukan tiruannya |
| Lisensi | GPL-3.0-or-later |
| Repo | Privat sampai gelombang pertama lolos uji, lalu publik |
| Platform | Diuji penuh di Linux dulu. Kode lintas platform sejak awal, Windows dan macOS menyusul lewat CI |
| Pengguna pertama | Penulis dokumen panjang: style, penomoran bab, daftar isi, caption, sitasi, footnote, section |
| Format asli | `.docx`. Bagian yang tidak dikenali disimpan kembali apa adanya |
| Susunan layar | Ribbon seperti Word: tab, kelompok, dan letak tombol |
| Arah visual | B, "Bidang warna": ikon dua warna, panel miniatur, section sebagai bidang berwarna di halaman. Lihat `desain/maket-visual` |
| Logika visual | Lapisan struktur: satu tombol menampilkan batas section, jangkar gambar, page break, dan header yang terhubung |
| Tambahan di atas Word | Sitasi lengkap: BibTeX, RIS, DOI, dan gaya CSL |
| AI | Opsional, mati secara bawaan, memakai kunci API sendiri atau model lokal. Gelombang akhir |
| Bahasa antarmuka | Inggris |
| Kolaborasi | Semua perubahan dicatat sebagai operasi yang bisa digabung sejak awal. Sunting bersamaan di gelombang akhir |
| Makro | VBA disimpan tetapi tidak dijalankan. Skrip sendiri dengan akses terbatas di gelombang akhir |
| Ukuran kecocokan dengan Word | Tanpa Word asli: aturan resmi format, file uji berlisensi terbuka, dan jejak tata letak yang ditulis Word di dalam `.docx` |

## Belum diputuskan

- Toolkit tampilan (menunggu riset teknologi Rust)
- Isi gelombang pertama
