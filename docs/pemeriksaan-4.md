# Pemeriksaan gelombang 3

Tiap tahap diperiksa dua peninjau terpisah: satu terhadap aturan kode, satu terhadap spesifikasi. Yang
berat dan sedang diperbaiki sebelum tahapnya ditutup; sisanya dicatat di sini.

## Tahap 1: font dan sambungan huruf

| Temuan | Sekarang |
| --- | --- |
| Huruf Arab ikut bersambung ke huruf di seberang tab, akhir baris, gambar, atau nomor daftar | Sambungan putus di sana, sesuai standar Unicode |
| Kata yang sebagian hurufnya berbeda warna bisa digambar dengan dua font, sehingga sambungannya putus | Satu kata selalu memakai satu font, juga dengan tatwil dan harakat pada huruf Suryani |
| Cambria, Georgia, dan MS Sans Serif tidak punya pengganti untuk huruf Arab dan Ibrani | Punya, menurut jenis hurufnya |
| Nama font seperti "Arial Bold" kehilangan tebalnya pada huruf Arab | Tetap tebal |
| Angka dan tanda di samping huruf Arab ikut dirapatkan (kerning) walaupun dokumennya tidak meminta | Hanya huruf yang bersambung yang selalu memakai aturan fontnya |
| Font yang dipilih untuk sebuah huruf bergantung pada urutan berkas di cakram | Urutannya tetap di semua komputer |
| Pemisah baris di dokumen Latin diambil dari font Arab yang baru | Font kanan-ke-kiri dipakai paling akhir untuk tanda lain |

Hasil ukurnya: 1.068 dokumen setelan punya halaman dan baris yang sama dengan sebelum tahap ini, kecuali
tiga yang memang memuat huruf Arab, Ibrani, atau tanda ℃. Semua 110 dokumen berhuruf kanan-ke-kiri di
korpus terekspor menjadi PDF.

### Belum

- Tinggi baris Traditional Arabic, Simplified Arabic, Arabic Typesetting, Sakkal Majalla, dan David
  mengikuti font penggantinya, karena angka aslinya tidak diketahui.
- Teks Arab yang disalin dari PDF bisa memuat lam-alif yang terbalik di sebagian pembaca PDF, yaitu yang
  memakai Poppler. PDF buatan LibreOffice berlaku sama.
