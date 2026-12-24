# Pemeriksaan gelombang 2

Tiap tahap diperiksa dua peninjau terpisah: satu terhadap aturan kode, satu terhadap spesifikasi. Yang
berat dan sedang diperbaiki sebelum tahapnya ditutup; sisanya dicatat di sini.

## Tahap 1: harian dan mode gelap

| Temuan | Sekarang |
| --- | --- |
| Menyeret teks menghapus catatan kaki, komentar, dan bookmark di dalamnya | Ikut pindah. Bookmark, tautan, dan komentar yang tepat mengapit teks yang dipilih juga ikut, saat diseret maupun dipotong |
| Setelah mengurutkan, bagian lain yang terpilih, sehingga perintah berikutnya mengenai teks yang salah | Yang diurutkan tetap terpilih |
| "Inside Borders" pada paragraf tanpa bingkai menulis garisnya ke berkas tetapi tidak menggambarnya | Tergambar, di layar dan di PDF |
| Di halaman gelap, teks di atas foto bisa hilang, dan garis hitam pada gambar tembus pandang tidak terlihat | Gambar beralas putih, dan yang ada di atasnya tetap memakai warnanya sendiri |
| Dengan ¶ menyala, "Current Page" bisa mengekspor halaman lain karena teks tersembunyi ikut dihitung | Nomor halaman dihitung seperti di kertas |
| Kotak Find menutupi hasil pencarian bila antarmuka diperbesar | Ruang di bawah kotak ikut diperbesar |
| Kode warna yang salah di dialog Borders diam-diam menjadi "Automatic" | Tidak menggambar apa pun, dan kursor pindah ke kode itu |
| Dua jendela dengan ukuran berbeda bisa saling memakai ukuran | Tiap jendela memakai ukurannya sendiri, juga saat mouse bergerak |
| Format painter mengambil format paragraf walaupun tanda paragrafnya tidak dipilih | Hanya bila tanda itu dipilih, seperti di Word |
| Ctrl yang ditekan setelah mouse berhenti bergerak tidak dihitung saat teks diletakkan | Dihitung saat tombol mouse dilepas |

### Belum

- Spasi di sekitar kata yang diseret atau ditempel tidak dirapikan sendiri seperti di Word.
- Tanda di ujung sel dan baris tabel berupa ¶, belum ¤. Tanda hubung tetap dan jangkar gambar belum bertanda.
- Penggaris belum menampilkan batas kolom tabel dan section berkolom. Garis kisi halaman belum ada.
- Fitur OpenType (ligatur, bentuk angka, kumpulan gaya), efek teks, tombol "Set As Default" di dialog Font, Spike, dan Enclose Characters belum ada.
- Pola arsiran, bayangan, garis tiga dimensi, dan jarak garis dari teks tampil dan tersimpan utuh, tetapi belum bisa diatur. Garis tepi halaman menyusul di tahap 2.
- Pemisah kolom untuk mengurutkan hanya tab, koma, titik koma, dan spasi.
- Format painter bekerja di dalam satu jendela.
- GPUI hanya memberitahu ukuran huruf desktop di Wayland. Di X11, ukurannya dipilih di View > Appearance.
- Dua hal belum bisa dipastikan tanpa Word: urutan Shift+F3 (Write: huruf kecil, kapital, lalu kapital di awal kata), dan apakah butir daftar yang lebih dalam ikut induknya saat diurutkan (Write: ikut).
