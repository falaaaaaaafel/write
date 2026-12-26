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
- Penomoran catatan kaki per section dan catatan kaki di dalam kolom menyusul di tahap 5. *Selesai.*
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

Nomor judul dibandingkan dengan daftar isi yang disimpan Word di 153 dokumen korpus: 4518 sama. Yang
berbeda, semuanya bukan karena cara menghitung:

| Dokumen | Berbeda | Sebabnya |
| --- | --- | --- |
| `sd-2517-localized-heading-styles` | 131 | Kata di dalam nomornya diganti teks tiruan; angkanya cocok |
| `complex2005_12rtm` | 29 | Nomor judulnya dihapus setelah daftar isinya dibuat |
| `test15` | 25 | Satu judul dihapus dengan track changes, tetapi masih dihitung. Menyusul di gelombang track changes |

### Belum

- List Styles (daftar bernama yang bisa dipakai ulang) belum bisa dibuat. Yang ada di berkas tampil dan tersimpan utuh, dan level-levelnya bisa diubah.
- Dialog level belum mengatur huruf nomornya, tab di belakangnya, "Set for All Levels", dan jangkauan perubahannya.
- Bila judul memakai beberapa daftar, dialog menampilkan daftar milik judul tempat kursor berada, satu per satu.
- Judul di dalam content control tampil di daftar judul, tetapi tidak bisa dipindah atau dihapus dari sana.
- Memilih skema lalu "None" tidak mengembalikan indentasi yang tadinya ditulis di style Heading. Undo mengembalikannya.
- Nomor yang diketik dalam bentuk lain dari skemanya, seperti "1. Intro" untuk skema "BAB I", tidak ikut dihapus.
- Belum bisa dipastikan tanpa Word: apa yang terjadi pada daftar biasa saat galeri mengganti nomor bab, dan pada bookmark yang melintasi batas bab.

## Tahap 4: field dan rujukan

| Temuan | Sekarang |
| --- | --- |
| Memasang atau menghapus daftar isi ikut menghapus gambar, persamaan, atau sebagian bookmark di sekitarnya | Yang bukan bagian daftar isi tidak tersentuh |
| Beberapa daftar isi di satu paragraf, atau daftar isi yang dikunci, ikut ditulis ulang atau rusak | Tiap daftar berdiri sendiri. Yang dikunci, dan yang memuat batas section, dibiarkan dengan penjelasan |
| Rujukan yang saling menunjuk bisa membuat Write berhenti merespons | Ada batas kedalaman dan panjang; yang melewatinya memakai hasil terakhirnya |
| Menyisipkan satu caption menulis ulang semua caption berlabel sama, termasuk yang dikunci dan yang bernomor lampiran | Hanya nomor yang memang berubah |
| Label seperti "Abb." atau "Supplementary Figure" menghasilkan daftar gambar yang kosong | Daftarnya terisi, dengan nama yang dipakai Word |
| Bookmark yang kosong menghapus isi rujukannya | Rujukan memakai hasil terakhirnya |
| Mengubah alamat tautan membuang ScreenTip dan targetnya | Bertahan |
| Teks yang diketik di dalam daftar isi atau nomor caption hilang tanpa kabar saat diperbarui | Ditolak dengan penjelasan. Backspace memilih seluruhnya dulu, lalu menghapusnya |
| Judul baru dari panel kiri bisa masuk ke dalam daftar isi | Ditolak dengan penjelasan |
| Dokumen yang meminta pembaruan field (`dirty`, `updateFields`) dibuka tanpa pertanyaan | Bertanya "Update?" saat dibuka, seperti Word |
| Judul yang dimulai dengan pemisah halaman mendapat nomor halaman sebelumnya | Nomor halamannya sendiri |
| Judul "Contents" mendapat nomor bab | Tidak bernomor. Di korpus, 41 dari 65 dokumen seperti itu mematikannya di style |
| Garis titik di depan nomor halaman dan tab "bar" tidak pernah tergambar, sejak gelombang 1 | Tergambar menurut aturan yang diukur dari PDF Word (TB-08, TB-09), dan tidak dibacakan pembaca layar |
| Style karakter milik judul di awal paragraf biasa tidak masuk daftar isi | Masuk, hanya bagian itu (FD-12) |
| Gambar yang menjadi satu-satunya isi sebuah tautan tidak bisa dijatuhkan di belakang tautan itu | Pindah, dan tautan yang kosong ikut hilang |
| Gambar melayang yang paragrafnya pindah ke halaman berikut tidak lagi terpilih | Tetap terpilih |

### Dibandingkan dengan Word

Write menghitung ulang field di 10.000 lebih berkas korpus, lalu hasilnya dibandingkan dengan yang
disimpan Word. Yang berbeda diperiksa per dokumen sampai ketemu sebabnya.

| Field | Sama | Berbeda | Sebab yang berbeda |
| --- | --- | --- | --- |
| Daftar isi dan daftar gambar | 136 tabel | 129 tabel | Lihat di bawah |
| `REF` | 3396 | 783 | 655 di `cn-1-labels`, yang hasil simpanannya berupa "?"; 76 di dua dokumen yang kata-katanya diganti teks tiruan; 21 di `cn-1-labels-word365`, karena paragraf yang dihapus dengan track changes masih mendapat nomor; sisanya berkas uji dengan hasil kosong atau teks yang diubah belakangan |
| `SEQ` | 413 | 171 | Kebanyakan di berkas uji yang hasilnya dikosongkan (`word-seq`, `word-seq-clean`, `complex0`); sisanya caption yang dihapus atau dipotong setelah disimpan |
| `STYLEREF` | 36 | 21 | 18 di `complex2005_12rtm`, yang nomor judulnya dihapus belakangan; sisanya hasil sementara, dan satu titik di akhir label |

Daftar isi yang berbeda, 129 tabel di 98 berkas (sebagian di antaranya salinan):

- **Belum pernah diisi.** Hasil simpanannya kosong, "No table of contents entries found.", atau "Update
  field in Word.", padahal dokumennya punya judul (`docx_lots_of_comments`, `solar-system`, sebagian `input`).
- **Dibuat program lain.** `sample`, `typing-perf-521pp`, dan turunannya menaruh `w:ptab` di depan nomor
  halamannya, yang tidak dibaca alat pembandingnya. Judulnya sama, tetapi setiap baris terhitung berbeda;
  `typing-perf-521pp` sendirian menyumbang 26.800 baris.
- **Dokumennya disunting setelah tabelnya dibuat.** Judul ditambah, dihapus, diberi nama baru, atau kehilangan
  nomornya (`tdf164499`, `tdf164905`, `complex2005_12rtm`, `FssWopi…`, `File Server SMB2…`, `comment`, `HC031`).
- **Isinya dipotong.** Tabelnya masih utuh, badannya tinggal sebagian atau diganti teks tiruan
  (`tdf158360`, `floattable-from-bottom`, `complex_400p`, `partitionedFieldInstructions`, `sd-2517-localized-heading-styles`).
- **Bentuk tanda hubung.** Write memakai tanda hubung tetap di daftar isi bila judulnya memakainya. Hasilnya
  tampak sama; alat pembandingnya yang membedakan keduanya (tiga undang-undang bernama `input`).
- **Berkas uji buatan tangan.** Isi tabelnya tidak pernah dihitung (`redline-ends-before-toc`, `toc0`, `hl-fields`).

Garis titik dibandingkan dengan PDF Word di 78 dokumen: 956 baris bertanda sama persis, 161 berbeda jumlah
tandanya. Pada semua yang berbeda, teks di sekitarnya berada di tempat lain, karena font pengganti,
pembulatan lebar teks di Word, atau baris rata "distributed". Tidak ada yang berbeda karena aturan garisnya.

### Belum

- Mengunci, membuka kunci, dan mengubah field menjadi teks (Ctrl+F11, Ctrl+Shift+F11, Ctrl+Shift+F9), menampilkan kode field (Shift+F9, Alt+F9), dan dialog Field umum belum ada. Yang dikunci di berkas dihormati.
- Dihitung sendiri: daftar isi, daftar gambar, `SEQ`, `STYLEREF`, `REF`, `PAGEREF`, dan nomor halaman. Yang lain, seperti `IF`, `DATE`, `LISTNUM`, dan `AUTONUM`, menampilkan hasil terakhirnya. `NOTEREF` menyusul di tahap 5. *Selesai.*
- `REF` yang mencakup beberapa paragraf dan `\p` dalam bahasa selain Inggris memakai hasil terakhirnya.
- Rujukan ke sesuatu yang sudah dihapus tetap menampilkan hasil terakhirnya. Word menampilkan pesan kesalahan; Write belum memberi tahu.
- Paragraf yang dihapus dengan track changes masih mendapat nomor. Menyusul di gelombang track changes.
- Judul bernomor di dalam kotak teks masuk daftar isi tanpa nomornya. Titik di akhir nomor pada `\w` belum dibuang.
- Judul yang menyatu di awal paragraf (FD-12) belum tampil di panel judul.
- Caption gambar melayang ditaruh sebagai paragraf biasa di dekat jangkarnya, bukan di dalam kotak teks.
- Caption otomatis hanya untuk gambar dan tabel yang dipasang dengan tombol Write.
- Bab yang bernomor "BAB I" memberi "Gambar I.1", sama seperti Word. Angka Arab untuk caption belum ditawarkan.
- ScreenTip tautan tersimpan utuh, tetapi belum bisa diubah. Tautan hanya ke `http`, `https`, dan `mailto`; yang lain sengaja ditolak.
- "No table of contents entries found." dan teks sejenis selalu berbahasa Inggris.
- Paragraf dengan lebih dari 500 field, hasil yang lebih panjang dari 20.000 huruf, dan rantai lebih dari 40 rujukan memakai hasil terakhirnya. Itu batas terhadap berkas jahat.
- Baris rata "distributed" yang memuat tab belum disebar seperti di Word. Tebal garis tab "bar" belum terukur.
- Yang tidak bisa dipastikan tanpa Word: apa yang terjadi bila bagian berstyle judul (FD-12) berada di tengah paragraf. Satu dokumen Word menunjukkan bagian itu tidak ikut.

## Tahap 5: catatan kaki dan catatan akhir

Aturan letaknya diukur dari PDF buatan Word dan ditulis di `riset/03-aturan-tata-letak-word.md` (FN-01 sampai
FN-17, EN-01 sampai EN-05, PG-10). Aturan lama yang hanya bersandar pada dokumentasi diganti dengan hasil ukurannya.

| Temuan | Sekarang |
| --- | --- |
| Selama catatan yang panjang belum habis, teks sudah berlanjut di halaman yang sama | Halaman itu hanya berisi catatan, seperti di Word |
| Tinggi garis pemisah satu nilai tetap, dan yang dibawa dokumen selalu dipakai | Setinggi paragrafnya. Yang dibawa dokumen dipakai bila disebut di pengaturannya; selebihnya bawaan Word |
| Nomor catatan selalu berurutan di seluruh dokumen | Mengikuti section: bentuk angka, nomor awal, dan mulai lagi per section atau per halaman |
| Catatan di section berkolom selebar halaman | Diratakan di kolom-kolomnya, atau dalam jumlah kolom yang diminta |
| Catatan akhir selalu di akhir dokumen, dan mengalir bersama teks di section berkolom | Juga di akhir section, dan diratakan terpisah dari teksnya |
| Catatan hilang ketika kolom di atasnya diratakan, ketika barisnya tidak muat di halaman mana pun, atau ketika rujukannya di sel gabungan dalam tabel bersarang | Tampil |
| Teks yang disalin membawa rujukan ke catatan yang sama, sehingga satu catatan tampil dua kali | Salinannya mendapat catatan sendiri |
| Mengubah jenis catatan membuang bookmark dan komentar di dalamnya, lalu mengetik di sana gagal | Ikut pindah |
| Memblok dari teks sampai ke catatan memilih sesuatu yang tidak bisa disunting | Pilihan tetap di teks, atau di satu catatan tempat ia dimulai |
| Setelah mengubah daftar isi yang baris pertamanya juga didaftar oleh daftar isi lain, Write mengira kursornya di luar daftar | Kursor tetap di dalamnya |
| Catatan di tabel dan bingkai yang dililit teks tidak tampil di mana pun | Di bawah halaman tempat tabel atau bingkainya berada, seperti di Word (FN-17) |
| Catatan hilang bila tandanya di sel yang sangat sempit dalam daftar bertanda | Tampil |
| Memblok di catatan akhir bisa keluar ke teks di atasnya, dan kursor tersangkut di paragraf yang tidak tampil | Pilihan berhenti di tepi catatannya, dan paragraf seperti itu dilewati |
| Backspace di catatan yang kosong tidak menjelaskan cara menghapus catatannya | Ada pesan yang menjelaskannya |
| Kata dianggap bersambung melewati tepi tautan dan tanda catatan, sehingga format yang dipilih di situ mengenai huruf di seberangnya | Berlaku untuk huruf yang diketik berikutnya saja |
| Note Options untuk dokumen yang section-nya berbeda-beda menyamakan semuanya, walau yang diubah hanya garisnya | Mulai dari "This section"; yang tidak diubah dibiarkan |
| Pembaca layar membaca catatan sebagai teks biasa di tengah halaman | Dibaca sesudah teks halamannya, dengan nama "Footnote" atau "Endnote" |
| Header kosong yang baru dibuka hilang saat ditinggalkan, lalu "Delete" di panel judul menghapus bab yang salah bila daftar isi disegarkan di antaranya. Sudah ada sejak tahap 4 | Yang terhapus bab yang dipilih; begitu juga menambah dan memilih bab |

### Ukuran

- **Halaman sama dengan Word.** Kumpulan utama (1.375 dokumen): 97,1 %, dan 91,5 % untuk yang dua halaman ke atas (tahap 4: 97,0 % dan 91,3 %). Kumpulan kedua (240 dokumen uji yang sengaja sulit, banyak di antaranya tentang catatan): 78,8 % dan 75,5 % (tahap 4: 76,7 % dan 73,0 %).
- **Nomor pada rujukan ke catatan (`NOTEREF`)** dihitung ulang dan dibandingkan dengan yang disimpan Word di 28 berkas: 42 dari 55 sama. Dua berbeda karena berkasnya memang uji yang isinya "OLD". Sebelas tidak dihitung karena bookmark-nya tidak ada, tidak berisi catatan, atau sudah berupa pesan kesalahan di Word.
- **Buka lalu simpan** 10.573 berkas: 10.453 tanpa kehilangan, 0 dengan kehilangan, 89 bukan dokumen Word, 31 rusak sejak semula.
- **Kecepatan** per ketukan di 200 halaman: sekitar 25 ms, tidak berubah dari tahap 4.
- **Uji acak** 18.000 rangkaian perintah lolos, setelah kesalahan bab di atas ditemukan olehnya dan diperbaiki. Sesudah itu masih ada satu perbaikan kecil di tata letak (teks di kolom sebelah baris yang catatannya mengisi sisa halaman), diuji lagi dengan 2.500 rangkaian dan kedua kumpulan dokumen.

### Belum

- Bila kolom section tidak sama lebar, Word membagi catatan ke kolom-kolom itu; Write memakai satu lebar. Tidak satu pun dari 471 dokumen pembanding memilikinya.
- `NOTEREF` dengan `\p` ("above" atau "below") memakai hasil terakhirnya.
- Pemberitahuan lanjutan catatan (*continuation notice*) ditampilkan bila dokumennya membawanya, tetapi belum bisa ditulis di Write.
- Jumlah kata di bilah bawah menghitung teksnya saja, tanpa isi catatan.
- Tanda buatan sendiri seperti \* pada sebuah judul ikut tertulis di daftar isi dan panel judul. Belum dipastikan apakah Word juga begitu.
- Garis di atas lanjutan catatan tidak bisa diatur terpisah dari garis di atas catatannya.
- Di PDF, tanda catatan belum menjadi tautan ke catatannya.

## Tahap 6: sitasi dan daftar pustaka

Bentuk simpanan Zotero, mesin sitasi, dan percakapan dengan Zotero dijelaskan di `riset/05-sitasi.md`.

| Temuan | Sekarang |
| --- | --- |
| Berpindah ke gaya bercatatan kaki memindahkan catatan yang juga berisi teks lain, dan kalimat di depan sitasinya terlepas | Yang dipindahkan hanya catatan yang isinya sitasi saja |
| Satu sumber baru di daftar pustaka membuat format yang dipasang tangan pindah ke entri lain | Baris lama dikenali dari isinya, jadi formatnya tetap di entrinya |
| Sitasi di kotak teks tidak ikut dihitung: nomornya melompat dan sumbernya hilang dari daftar pustaka | Ikut dihitung dan ditulis ulang |
| Sitasi yang datanya hanya ada di pustaka Zotero mengosongkan entrinya di daftar pustaka | Entri lamanya dipertahankan. Bila barisnya tidak bisa dibedakan, daftarnya dibiarkan |
| Teks yang ditempel dari dokumen lain membuat satu buku tercatat sebagai dua sumber | Dikenali sebagai sumber yang sama |
| Zotero menjawab setelah dokumennya disegarkan, dan sitasinya masuk di tempat yang salah | Dokumen disegarkan sebelum percakapan dimulai dan diam selama dialognya terbuka |
| Sitasi baru ditulis sebagai field di dokumen yang sitasinya disimpan sebagai bookmark, sehingga ada dua sistem berdampingan | Ditolak, dengan pesan cara mengubahnya di Zotero |
| Sumber atau gaya yang diubah tidak selalu mengubah sitasi yang sudah ada | Langsung terlihat |
| `and others` di BibTeX menjadi nama orang, tanda kutip di dalam kurung kurawal memotong judul, dan berkas Windows salah huruf | Menjadi "et al.", utuh, dan terbaca |
| Gaya sitasi yang merujuk dirinya sendiri menghentikan program, dan berkas gaya yang rusak ditolak tanpa sebab | Ditolak dengan pesan yang menyebut sebabnya |
| Jendela tidak bisa ditutup selama Zotero bekerja | Percakapannya dilepas dulu, lalu ditanya seperti biasa |
| Setelah dibatalkan (Ctrl+Z), sitasi yang belum sempat disegarkan tetap basi | Disegarkan terhadap keadaan terakhir yang benar |
| Sitasi pertama setelah menempel teks bersitasi bisa masuk ke tengah sitasi lain | Masuk di tempat kursor |
| Sitasi, catatan, dan daftar pustaka bisa disisipkan di dalam daftar isi atau daftar pustaka, lalu hilang ketika daftarnya ditulis ulang. Untuk catatan sudah ada sejak tahap 5 | Ditolak, dengan pesan yang menyebut sebabnya |
| Klik tiga kali pada paragraf di bawah daftar isi lalu menyisipkan daftar menaruhnya di dalam daftar isi, dan hilang bersamanya. Sudah ada sejak tahap 4 | Berada di bawahnya |
| Gambar besar di catatan kaki tidak tampil bila ada gambar berlilit teks di paragraf yang sama. Sudah ada sejak tahap 5 | Tampil di halaman berikutnya |
| Isi satu halaman tidak tampil bila section-nya berkolom dan catatan akhirnya berisi gambar yang menempel di tepi atas halaman. Sudah ada sejak tahap 5 | Tampil |
| Gambar di sebuah judul tidak lagi terpilih setelah daftar isi disegarkan. Sudah ada sejak tahap 4 | Tetap terpilih |
| Daftar isi atau daftar pustaka yang disisipkan di tengah teks sitasi membelah sitasinya | Ditolak |
| Daftar isi yang memuat pemisah section boleh disunting. Tempelan yang ikut menghapus pemisah itu lalu hilang. Sudah ada sejak tahap 4 | Ditolak |
| Dengan gambar berlilit teks terpilih di samping daftar pustaka, tombol sitasi menyala padahal sitasinya ditolak | Tombolnya mati |

Sepuluh baris terakhir ditemukan oleh uji acak, bukan oleh peninjau.

### Ukuran

- **Uji resmi CSL:** 828 dari 845 lolos. Yang 17 tercatat dengan sebabnya.
- **Dokumen nyata buatan Zotero:** 190 dari 190 sitasi sama dengan yang disimpan Zotero.
- **Halaman sama dengan Word** tidak berubah dari tahap 5: 97,1 % dan 91,5 % di kumpulan utama, 78,8 % dan 75,5 % di kumpulan kedua.
- **Buka lalu simpan** 10.573 berkas: 10.453 tanpa kehilangan, 0 dengan kehilangan, 89 bukan dokumen Word, 31 rusak sejak semula.
- **Kecepatan** per ketukan: 21 ms di 200 halaman, 3 ms di dokumen berisi 1.500 sitasi. Menambah satu sitasi di sana 0,3 detik.
- **Uji acak** 48.000 rangkaian perintah lolos setelah perbaikan terakhir.

### Belum

- **Zotero yang berjalan belum pernah dicoba.** Percakapannya diuji dengan tiruan, dan kode sitasinya dibandingkan dengan yang tersimpan di dokumen nyata. *Dicoba di tahap 9; dua kesalahan ditemukan dan diperbaiki.*
- **Pencarian DOI diuji dengan server tiruan.** Alamat doi.org tidak bisa dijangkau dari mesin tempat Write dibuat.
- Sitasi di kotak teks tidak bisa menjadi catatan kaki, dan tidak bisa dihapus satu per satu dari Zotero.
- Teks sitasi yang diubah tangan di Word dihormati, tetapi di Write sendiri belum ada cara mengubahnya. Yang diketik di dalam sitasi ditolak.
- Dokumen dengan sitasi berbentuk bookmark hanya bisa dibaca.
- Pratinjau di dialog dihitung pada setiap ketikan: 0,08 detik di dokumen berisi 1.500 sitasi.

## Tahap 7: indeks dan rujukan hukum

Bentuk tanda, baris, dan section-nya diukur dari dokumen buatan Word dan ditulis di `riset/06-indeks.md`.

| Temuan | Sekarang |
| --- | --- |
| Menandai dari berkas daftar kata menaruh tanda di tengah kata, atau di dalam kode tanda lain, bila istilahnya tumpang tindih seperti `Vitamin` dan `Vitamin C` | Tandanya berdampingan, masing-masing tepat di belakang katanya |
| Tanda bisa ditaruh di dalam daftar isi atau indeks, lalu hilang ketika daftarnya ditulis ulang | Ditolak, dengan pesan yang menyebut sebabnya |
| Menghapus teks melewati beberapa paragraf meninggalkan ujung field tanpa pasangannya | Ujungnya ikut terhapus atau tetap bersama field-nya |
| Setiap kali kolom indeks diganti di dokumen dengan "Different First Page", bertambah satu pemisah section dan satu paragraf kosong | Jumlah section tetap, dan setelah indeksnya dihapus dokumen kembali seperti semula |
| Menghapus semua tanda sekaligus tidak mengubah indeksnya | Indeksnya mengatakan tidak ada entri. Daftar yang tandanya sudah hilang sejak dokumen dibuka tetap dibiarkan |
| Menghapus paragraf yang memuat rujukan lengkap sebuah perkara mengeluarkan perkara itu dari daftar, padahal masih dirujuk di tempat lain | Rujukan berikutnya menerima teks lengkapnya |
| Tabel yang diganti kategorinya tetap berjudul kategori lama, dan yang sempat kosong berjudul "No table of authorities entries found." | Judulnya benar. Judul yang diganti penulis tetap |
| Indeks satu kolom di teks berkolom dua tampil dalam dua kolom | Punya section sendiri dengan satu kolom, seperti di Word |
| Nomor halaman rata kanan tetap di tempat lama setelah margin atau kolomnya diubah | Mengikuti tepi kolomnya |
| Tab di kode field ditulis sebagai karakter tab, yang di berkas berarti spasi | Ditulis seperti Word |
| Satu halaman tertulis dua kali di dekat sebuah rentang: `1, 1–2, 1` | `1, 1–2` |
| Tanda yang disimpan sebagai field sederhana tidak terbaca | Terbaca |
| Dialog menawarkan kolom untuk indeks di sel tabel, yang tidak bisa punya kolom | Pilihannya tidak ditampilkan |
| Di dokumen yang daftarnya memuat dokumen lain (field `RD`), indeks baru masuk tanpa isi dan tanpa pesan | Ditolak, dengan pesan yang menyebut sebabnya. Tempat field-nya terlihat di tampilan ¶ |
| Mengubah indeks kadang memindahkan kursor ke indeks lain di dekatnya | Kursornya tetap di indeks yang diubah |

### Ukuran

- **Dibandingkan dengan isi yang disimpan Word:** 38 indeks dan daftar rujukan hukum di 23 dokumen. Dari 456 baris,
  448 sama teksnya dan 377 juga sama nomor halamannya. Delapan baris yang berbeda ada di dokumen uji yang isinya
  sengaja tidak cocok dengan tandanya, atau yang tandanya hilang. Sisanya beda halaman, karena dokumennya sudah
  disunting setelah indeksnya dibuat atau pergantian halamannya berbeda.
- **Buka lalu simpan** 10.573 berkas: 10.453 tanpa kehilangan, 0 dengan kehilangan, 89 bukan dokumen Word, 31 rusak
  sejak semula.
- **Halaman sama dengan Word** tidak berubah: 97,1 % dan 91,5 % di kumpulan utama, 78,8 % dan 75,5 % di kumpulan kedua.
- **Kecepatan** per ketukan di 200 halaman: 18 sampai 22 ms.
- **Uji acak** 48.000 rangkaian perintah lolos setelah perbaikan terakhir.

### Belum

- Bahasa pengurutan indeks tidak bisa dipilih. Yang tertulis di dokumen (`\z`) dihormati, dan indeks baru memakai
  bahasa dokumennya.
- Belum ada pilihan rupa siap pakai (Classic, Fancy, Modern). Rupanya mengikuti style `Index 1` sampai `Index 9`.
- Kategori rujukan hukum tidak bisa diberi nama sendiri; nomor 8 sampai 16 tampil sebagai nomor.
- Tidak ada "Next Citation", dan dialognya tertutup setelah satu tanda.
- Perkara yang sisa tandanya hanya ada di kotak teks tidak menerima teks lengkap dari tanda yang dihapus.
- Dua hal di Word belum dipastikan: cara membaca `\“` di kode tanda, dan apa yang tampil untuk perkara yang tidak punya
  rujukan lengkap.

## Tahap 8: ejaan

Kamusnya dari LibreOffice (Indonesia, Inggris Amerika, Inggris Britania), ditambah kata yang sering dipakai di teks
nyata tetapi tidak ada di sana. Untuk bahasa Indonesia ada juga aturan awalan dan akhiran, karena tidak ada daftar yang
memuat semua bentukannya. Semuanya disertakan di aplikasi dan tidak perlu internet.

| Temuan | Sekarang |
| --- | --- |
| Memperbaiki atau mengganti kata menghapus huruf yang sudah dicoret oleh pelacak perubahan di tengahnya | Yang dicoret tetap ada, juga pada cari dan ganti |
| Panel tidak menemukan kata yang baru saja diketik, padahal kata itu yang ingin diperiksa | Ditemukan |
| Kata di kiri dan kanan sebuah rumus dianggap kata yang sama ditulis dua kali | Rumusnya memisahkan keduanya |
| Kata yang sebagian hurufnya tersembunyi ditandai salah | Tidak diperiksa |
| Isian formulir tidak diperiksa | Diperiksa seperti teks lain |
| Dua tiga kata pendek yang kebetulan ada di bahasa lain, seperti `teh cat`, lolos dari pemeriksaan | Bahasa lain baru dipakai bila jelas lebih banyak hurufnya yang dikenal |
| Teks yang mengaku berbahasa Belanda atau Prancis tetapi jelas berbahasa Inggris atau Indonesia tidak diperiksa | Diperiksa, kecuali yang mengaku Melayu atau Skotlandia karena terlalu mirip |
| Pembetulan yang tidak ada di kamus langsung ditandai salah lagi | Yang ditulis penulis dianggap benar |
| "Change All" mengecilkan huruf besar sebuah nama | Huruf besarnya tetap |
| "Ignore Once" tidak berlaku lagi setelah kata di sebelahnya diubah | Tetap berlaku |
| Kata yang sedang dirangkai lewat metode input ditandai sebelum selesai | Ditandai setelah selesai |
| Menambah satu kata ke kamus memeriksa ulang seluruh dokumen | Hanya paragraf yang memuat kata itu |
| Kamus pribadi yang tidak terbaca ditimpa dengan berkas baru, dan kegagalan menyimpan tidak diberitahukan | Berkasnya dibiarkan, dan ada pesan |
| Kata yang masih di kotak ketik dialog Dictionary hilang saat "Save" ditekan | Ikut disimpan |
| Dari papan ketik, fokus hilang dari panel ketika jenis kesalahannya berganti | Selalu pindah ke tombol atau kotak utama |
| Bila pemeriksaan gagal, panel mengatakan "No mistakes" | Mengatakan bahwa ejaannya tidak bisa diperiksa |
| Menyembunyikan garis merah melompatkan halaman ke kursor | Halamannya diam |
| Menu klik kanan pada tautan yang salah eja tidak memuat semua pilihannya | Muat |

### Ukuran

- **Dibandingkan dengan tanda yang disimpan Word** di 352 dokumen (108.424 kata). Kelebihan di sisi Write adalah nama,
  nama kode seperti `OrderDate`, dan `Centre`. Kelebihan di sisi Word adalah kata Inggris di teks yang mengaku
  berbahasa lain, dan teks yang bahasanya tidak punya kamus di sini. Tidak ada salah ketik Inggris yang ditandai Word
  tetapi terlewat di Write.
- **Salah ketik buatan** dari teks Wikipedia. Inggris (sekitar 1.990): 95,3 % ditandai, saran pertama benar 89,4 %, ada
  di daftar saran 99,5 %. Indonesia (3.993): 95,7 %, 91,5 %, dan 99,6 %. Sisanya kebetulan menjadi kata lain yang benar.
- **Kata Indonesia yang dikenal:** 95,3 % dari kata berhuruf kecil di contoh Wikipedia. Sisanya terutama istilah asing.
- **Kecepatan** di dokumen 137 halaman: membaca pertama kali 0,13 detik di belakang layar, termasuk memuat kamus, lalu
  0,4 ms per ketukan. Seluruh kamus memakai sekitar 21 MB memori.
- **Buka lalu simpan** 10.573 berkas: 10.453 tanpa kehilangan, 0 dengan kehilangan, 89 bukan dokumen Word, 31 rusak
  sejak semula. Setelah teksnya diubah, catatan Word bahwa ejaan dokumen itu sudah diperiksa (`w:proofState`) dibuang,
  supaya Word memeriksanya lagi.
- **Halaman sama dengan Word** tidak berubah: 97,1 % dan 91,5 % di kumpulan utama, 78,8 % dan 75,5 % di kumpulan kedua.
- **Uji acak** 48.000 rangkaian perintah lolos. Sebelumnya ia menemukan satu kesalahan lama: baris indeks bergaya tebal ditulis
  ulang setiap kali disegarkan. Itu sudah diperbaiki.

### Belum

- Bahasa selain Indonesia dan Inggris belum diperiksa, juga bila kamus Hunspell-nya terpasang di komputer.
- Panel ejaan (F7) hanya menjangkau isi dokumen dan catatannya. Di header, footer, dan kotak teks garis merahnya ada,
  dan sarannya ada di menu klik kanan.
- Bahasa bawaan seluruh dokumen belum bisa diganti dalam satu langkah; pilih semua teks dulu.
- Kata satu huruf yang tertulis dua kali (`a a cat`) tidak ditandai.
- Teks Inggris di dalam teks yang mengaku berbahasa lain dibaca sebagai Inggris Amerika.
- Kata yang dihapus dari kamus pribadi oleh Write lain yang sedang terbuka tetap dikenal sampai aplikasi dibuka ulang.
- Tata bahasa tidak diperiksa.

## Tahap 9: ukur dan kemas

Hasil pengukurannya di [hasil-gelombang-2.md](hasil-gelombang-2.md). Tabel ini memuat temuan kedua peninjau dan yang
ditemukan oleh Zotero sungguhan.

| Temuan | Sekarang |
| --- | --- |
| Teks header di samping gambar kehilangan baris (16 dari 30 kata pada satu contoh) | Semua barisnya tergambar |
| Gambar sebesar halaman di header melempar teks header keluar halaman, dan isi dokumen tinggal satu baris per halaman | Teks header dan isi halaman tetap di tempatnya |
| Spasi di kotak teks hilang bila berkasnya menyatakan spasi berlaku di elemen akar, dan ikut hilang saat disimpan | Tetap ada, di layar dan di berkas |
| Tabel menimpa garis bawah paragraf di atasnya bila keduanya bergaya sama tanpa jarak | Garisnya punya tempat |
| Halaman kosong tersisa bila akhir bagian memuat bookmark `_GoBack` dari Word | Tidak ada |
| Garis tiga lapis tipis-tebal-tipis digambar setebal lima kali ukurannya | Tebal dan celahnya mengikuti jenis garisnya |
| Isi sel gabungan menimpa garis baris terakhirnya bila sel-selnya berjarak | Berhenti di atasnya |
| Daftar pustaka baru dari Zotero langsung lenyap, karena Zotero diberi tahu bahwa daftarnya kosong | Tetap ada |
| Menyegarkan dari Zotero menandai dokumen "berubah" walaupun tidak ada yang berubah | Hanya bila ada isi yang berubah |
| Menekan pintasan seperti Ctrl+S saat Zotero bertanya membuang pertanyaannya, lalu Write dan Zotero saling menunggu | Hanya jawaban yang menutup pertanyaan |

### Belum

- Aturan yang ditandai "belum diukur" di `riset/03-aturan-tata-letak-word.md`, terutama teks header dan footer di balik
  gambar yang menempel ke halaman.
- Bila judul terakhir yang ditunjuk sebuah daftar isi diubah menjadi teks biasa, baris lamanya tetap ada sampai daftar
  itu diperbarui sendiri dengan "Update". Ini disengaja, supaya daftar buatan program lain tidak kosong karena suntingan
  di tempat lain.
- Daftar isi yang hanya menyebut nama style yang tidak ada di dokumen (misalnya nama dari Word berbahasa lain) dibiarkan
  seperti semula, juga saat "Update" ditekan, dan belum ada pesan yang mengatakannya.
