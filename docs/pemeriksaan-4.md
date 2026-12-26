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
tiga yang memang memuat huruf Arab, Ibrani, atau tanda ℃. Semua 108 dokumen berhuruf kanan-ke-kiri di
korpus terekspor menjadi PDF.

### Belum

- Tinggi baris Traditional Arabic, Simplified Arabic, Arabic Typesetting, Sakkal Majalla, dan David
  mengikuti font penggantinya, karena angka aslinya tidak diketahui.
- Teks Arab yang disalin dari PDF bisa memuat lam-alif yang terbalik di sebagian pembaca PDF, yaitu yang
  memakai Poppler. PDF buatan LibreOffice berlaku sama.

## Tahap 2: mengetik dan menyunting

| Temuan | Sekarang |
| --- | --- |
| Huruf pertama yang salah ketik menetapkan arah paragraf untuk seterusnya | Setelah huruf itu dihapus, huruf berikutnya yang menentukan |
| Paragraf rata kanan melompat ke kiri begitu huruf Arab pertama diketik | Teksnya selalu berada di sisi tempat barisnya mulai, seperti di Word |
| Klik di luar ujung baris masuk ke tengah kata terakhir bila kata itu berlawanan arah | Klik di sana berarti awal atau akhir baris, begitu juga Home dan End |
| Cari-dan-ganti membalik urutan kata Arab di sekitar kata yang diganti | Arah kata di sekitarnya tetap |
| Enter setelah kata Arab di daftar membalik nomor item berikutnya, "2." menjadi ".2" | Nomor mengikuti arah paragrafnya |
| Tanda yang hanya ada di aksara Arab, seperti ﴿ dan ،, tidak menentukan arah | Berlaku seperti hurufnya |
| Huruf Arab yang tidak bertanda di berkas digambar dengan font untuk teks bertanda | Memakai font `ascii`, sesuai aturan Word |
| Sel yang sudah berisi angka berbalik arah saat huruf Arab ditambahkan | Hanya paragraf yang kosong sebelum ketikan itu yang berbalik |
| Arah yang dipilih untuk beberapa paragraf hanya diingat untuk satu | Berlaku untuk semuanya, juga saat menempel |
| Teks Arab dianggap berbahasa Inggris oleh PDF dan pengurutan | Memakai bahasanya sendiri |
| Teks berformat yang ditempel, dan teks di dialog link, tidak mendapat arah | Mendapat arah |

Hasil ukurnya: dari 1.068 dokumen setelan, dua dokumen kini punya jumlah halaman yang sama dengan Word dan
tidak ada yang memburuk. Sebanyak 10.453 dari 10.573 berkas korpus tersimpan tanpa kehilangan, sama seperti
sebelumnya. Mengganti semua kata di dokumen 521 halaman memakan waktu yang sama, sekitar sepertiga detik.
Mengetik, pintasan, dan tombol Alt juga dicoba di aplikasi yang berjalan dengan tata letak keyboard Arab dan
Ibrani.

### Belum

- Tanda baca dan spasi di antara huruf Arab yang tidak bertanda tetap tidak bertanda, supaya ukuran dan
  tebalnya sama dengan huruf di sampingnya.
- Paragraf di tengah teks tempelan tidak berbalik bila ditempel di awal paragraf yang sudah berisi.
