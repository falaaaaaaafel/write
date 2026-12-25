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
- Penggaris belum menampilkan batas kolom tabel. Garis kisi halaman belum ada.
- Fitur OpenType (ligatur, bentuk angka, kumpulan gaya), efek teks, tombol "Set As Default" di dialog Font, Spike, dan Enclose Characters belum ada.
- Pola arsiran, bayangan, garis tiga dimensi, dan jarak garis dari teks tampil dan tersimpan utuh, tetapi belum bisa diatur.
- Pemisah kolom untuk mengurutkan hanya tab, koma, titik koma, dan spasi.
- Format painter bekerja di dalam satu jendela.
- GPUI hanya memberitahu ukuran huruf desktop di Wayland. Di X11, ukurannya dipilih di View > Appearance.
- Dua hal belum bisa dipastikan tanpa Word: urutan Shift+F3 (Write: huruf kecil, kapital, lalu kapital di awal kata), dan apakah butir daftar yang lebih dalam ikut induknya saat diurutkan (Write: ikut).

## Tahap 2: section dan kolom

| Temuan | Sekarang |
| --- | --- |
| Aplikasi berhenti bila margin menyisakan ruang yang lebih sempit dari satu kolom, lalu lebarnya diubah dengan panah | Angkanya tertahan, dan dialog menjelaskan bahwa ruangnya tidak cukup |
| Kolom selebar buatan sendiri untuk seluruh dokumen meluber di section yang halamannya lebih sempit | Tiap section memakai pembagian yang sama, disesuaikan dengan lebar halamannya. Berlaku juga saat gutter berubah |
| Menghapus atau menyeret teks yang melewati pemisah diam-diam mengganti halaman teks yang tersisa | Halaman teks yang tersisa bertahan |
| Menempelkan teks yang membawa pemisah mengganti halaman teks sebelum tempelan | Halaman di sekitarnya tidak berubah |
| "Link to Previous" menghapus header milik sendiri tanpa bertanya | Bertanya dulu, kecuali isinya memang sama |
| Hanya pemisah yang dipilih, lalu dipotong atau dihapus: tidak ada pertanyaan | Bertanya sama seperti saat pemisah dihapus dengan Backspace |
| Mengatur bagian yang sama dua kali membuat section kosong dan halaman kosong | Section yang sudah ada dipakai lagi |
| Paragraf setelah pemisah di akhir judul atau butir daftar ikut menjadi judul atau butir kosong | Menjadi paragraf biasa |
| Garis tepi untuk seluruh dokumen memakai garis yang berbeda dari yang tampak di dialog | Section yang belum bergaris memakai garis yang tampak |
| Setiap Enter menata ulang seluruh dokumen (117 ms di 521 halaman) | Hanya halaman yang berubah (17 ms), dan ada ujinya |

### Belum

- Garis tepi halaman bergambar, garis tiga lapis, bergelombang, dan berbayang tampil sebagai garis tunggal atau ganda. Berkasnya tetap utuh.
- Penomoran baris, perataan tegak "Justified", kotak "Start New Column", dan "Text Wrapping Break" belum ada.
- Penomoran catatan kaki per section dan catatan kaki di dalam kolom menyusul di tahap 5.
- Pemisah di dalam sel tabel atau content control tidak ditawarkan. Berkas yang punya dua pemisah di dalam satu content control dibaca sebagai satu section.
- Memasang pemisah di tengah paragraf lalu menekan Backspace menyisakan dua paragraf. Disengaja, supaya tidak ada format yang hilang.
- Garis di antara kolom hanya digambar di sebelah kolom yang berisi teks. Itu perilaku Word yang dikenal, tetapi belum diukur (SC-12).

## Tahap 3: bab

| Temuan | Sekarang |
| --- | --- |
| Memilih skema nomor bab mengganti nomor daftar biasa yang berbagi daftar dengan judul, dan "None" tidak mengembalikannya | Judul mendapat daftarnya sendiri. Bila daftar itu ikut menyebut nomor bab, seperti "Table 2-1", ia tetap ikut dan bentuknya tidak berubah |
| Style buatan sendiri yang punya level di daftar bab, seperti "Appendix A", kehilangan nomornya | Tetap bernomor |
| Mengubah satu level menghapus bentuk level lain yang hanya dimiliki satu daftar (`lvlOverride`) | Tiap level berubah di tempatnya sendiri |
| Hanya melihat Level 7 di dialog sudah melepas Heading 7 dari daftarnya | Melihat tidak mengubah apa pun. Format angka dan tanda yang tidak dikenal dialog juga bertahan |
| "Select Heading and Content" lalu Alt+Shift+Down ikut membawa judul berikutnya | Hanya bab yang dipilih. Yang dipindahkan tetap terpilih |
| Pilihan yang sama dengan Alt+Shift+Right menjadikan semua isi bab judul | Hanya judul yang berganti tingkat |
| Paragraf atau bab bisa masuk ke dalam daftar isi, lalu hilang saat daftar isinya diperbarui | Paragraf melompatinya. Bab yang tidak mungkin dipindahkan ditolak dengan penjelasan |
| Bookmark dan komentar yang melintasi batas bab berakhir sebelum mulai setelah babnya dipindah | Tetap mengapit bagian yang memuat ujungnya. Tanda di antara paragraf ikut dengan teksnya |
| Alt+Shift+Up di catatan kaki menukar catatannya, bukan paragrafnya | Paragrafnya yang pindah |
| Melipat judul membuat daftar judul melompat kembali ke kursor | Daftarnya tetap di tempat |
| Tepi panel yang dilepas di luar area kerja tidak menyimpan lebarnya | Tersimpan, di mana pun dilepas |
| Judul seperti "1 Timothy" kehilangan angkanya saat skema dipilih | Angka tanpa tanda baca hanya dihapus bila semua judul setingkat memilikinya dan cocok |
| Judul daftar isi yang diturunkan dari Heading 1 mendapat nomor bab | Tidak bernomor, kecuali memang sudah bernomor |
| Teks nomor yang terlalu panjang untuk Word diterima | Ditolak dengan penjelasan: paling banyak 31 karakter dan 9 nomor (NU-08) |
| `start` dan `lvlRestart` di dalam `lvlOverride/lvl` dipatuhi | Diabaikan seperti di Word (NU-03) |

Nomor judul dibandingkan dengan daftar isi yang disimpan Word di 153 dokumen korpus: 4517 sama. Yang
berbeda, semuanya bukan karena cara menghitung:

| Dokumen | Berbeda | Sebabnya |
| --- | --- | --- |
| `sd-2517-localized-heading-styles` | 131 | Kata di dalam nomornya diganti teks tiruan; angkanya cocok |
| `complex2005_12rtm` | 29 | Nomor judulnya dihapus setelah daftar isinya dibuat |
| `test15` | 25 | Satu judul dihapus dengan track changes, tetapi masih dihitung. Menyusul di gelombang track changes |
| `input` | 1 | Tanda hubung di dalam kode field terbaca sebagai teks oleh alat pembandingnya. Menyusul di tahap 4 |

### Belum

- List Styles (daftar bernama yang bisa dipakai ulang) belum bisa dibuat. Yang ada di berkas tampil dan tersimpan utuh, dan level-levelnya bisa diubah.
- Dialog level belum mengatur huruf nomornya, tab di belakangnya, "Set for All Levels", dan jangkauan perubahannya.
- Bila judul memakai beberapa daftar, dialog menampilkan daftar milik judul tempat kursor berada, satu per satu.
- Judul di dalam content control tampil di daftar judul, tetapi tidak bisa dipindah atau dihapus dari sana.
- Memilih skema lalu "None" tidak mengembalikan indentasi yang tadinya ditulis di style Heading. Undo mengembalikannya.
- Nomor yang diketik dalam bentuk lain dari skemanya, seperti "1. Intro" untuk skema "BAB I", tidak ikut dihapus.
- Belum bisa dipastikan tanpa Word: apa yang terjadi pada daftar biasa saat galeri mengganti nomor bab, dan pada bookmark yang melintasi batas bab.
