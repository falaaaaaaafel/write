# Keputusan produk

Diputuskan pemilik proyek satu per satu pada 23 Desember 2026. Ubah hanya jika ada bukti baru
yang mematahkannya, dan catat alasannya di sini.

| Hal | Keputusan |
|---|---|
| Nama | Write. Perintah dan paket memakai `write-app`, karena `write` sudah dipakai perintah Linux dan sebuah crate |
| Arti "semua fitur Word" | Semua fitur didaftar dan dikerjakan per gelombang. Sebuah fitur selesai hanya jika lolos uji otomatis. Tombol yang belum berfungsi tidak ditampilkan |
| Fitur milik layanan Microsoft | Dibuat padanannya, bukan tiruannya |
| Lisensi | GPL-3.0-or-later |
| Repo | Publik sejak 24 Desember 2026, setelah gelombang pertama lolos uji |
| Rilis | Rilis pertama di GitHub adalah 0.3.0, setelah dukungan kanan-ke-kiri selesai dan dicoba di komputer pemilik proyek. Semula 0.1.0, lalu 0.2.0; keduanya sudah terpasang dan dicoba, tetapi pemakaian pemilik proyek memerlukan teks Arab |
| Platform | Diuji penuh di Linux dulu. Kode lintas platform sejak awal, Windows dan macOS menyusul lewat CI |
| Pengguna pertama | Penulis dokumen panjang: style, penomoran bab, daftar isi, caption, sitasi, footnote, section |
| Format asli | `.docx`. Bagian yang tidak dikenali disimpan kembali apa adanya |
| Susunan layar | Ribbon seperti Word: tab, kelompok, dan letak tombol |
| Arah visual | Bernuansa iOS, "Pulau melayang": kelompok ribbon, panel, dan bilah status berupa pulau putih membulat di atas latar lembut. Lihat bagian "Tampilan" di bawah |
| Logika visual | Lapisan struktur: satu tombol menampilkan batas section, jangkar gambar, page break, dan header yang terhubung |
| Tambahan di atas Word | Sitasi lengkap: Zotero, BibTeX, RIS, DOI, dan gaya CSL. Disimpan dalam bentuk Zotero |
| AI | Opsional, mati secara bawaan, memakai kunci API sendiri atau model lokal. Gelombang akhir |
| Bahasa antarmuka | Inggris |
| Kolaborasi | Perubahan teks, paragraf, dan definisi dicatat sebagai operasi yang bisa digabung sejak awal. Undo dan berkas di dalam paket (gambar, header baru) belum. Sunting bersamaan di gelombang akhir |
| Makro | VBA disimpan tetapi tidak dijalankan. Skrip sendiri dengan akses terbatas di gelombang akhir |
| Ukuran kecocokan dengan Word | Tanpa Word asli: aturan resmi format, file uji berlisensi terbuka, dan jejak tata letak yang ditulis Word di dalam `.docx` |
| Toolkit tampilan | GPUI, dikunci di versi 0.3.0 dengan Rust 1.100.0 |
| Mesin tata letak | Ditulis sendiri. F-Office dan WordCraft tidak dipakai dan tidak dijalankan |
| Gelombang 1 | Editor inti. Rinciannya di [gelombang-1.md](gelombang-1.md) |
| Gelombang 2 | Dokumen panjang. Rinciannya di [gelombang-2.md](gelombang-2.md) |
| Gelombang 3 | Kanan-ke-kiri. Rinciannya di [gelombang-3.md](gelombang-3.md) |
| Cara kerja | Tangkapan layar aplikasi sungguhan dikirim di setiap tahap yang terlihat. Berhenti hanya jika butuh keputusan |

## Tampilan

Diputuskan pada 24 Desember 2026. Arah pertama (gaya B, "Bidang warna", di `desain/maket-visual`)
disempurnakan menjadi bernuansa iOS. Dari tiga maket di `desain/maket-ios` terpilih A, "Pulau
melayang", ditambah tiga hal dari maket lain. Gabungannya ada di sana sebagai maket D.

| Hal | Keputusan |
|---|---|
| Kadar iOS | Campuran: kartu putih membulat, warna sistem iOS, tombol pil, sakelar. Susunan ribbon tetap seperti Word |
| Ikon | Garis tipis untuk tombol kecil. Tombol besar dan judul section berupa ikon putih di ubin berwarna |
| Latar jendela | Mengikuti warna section yang sedang ditulis: biru, hijau, jingga, lalu berulang |
| Dialog | Daftar kartu putih di atas abu-abu, "Cancel" di kiri atas dan "Done" di kanan atas. Dialog ekspor memakai "Export", karena menekannya tidak menyelesaikan apa pun: jendela untuk memilih nama berkas menyusul |
| Lapisan struktur | Warna section di halaman sama dengan warnanya di panel kiri. Tanda di kiri teks menamai section; tanda di kanan memberitahu yang terjadi di ketinggian itu: pemisah halaman atau section, dan teks tempat gambar menempel. Header diberi warna section asalnya, jadi header yang mengikuti section lain langsung terlihat |
| Kaca | GPUI tidak bisa mengaburkan isi jendela, jadi kaca ditiru dengan warna tembus, tepi terang, dan bayangan |
| Gerakan | Halus dan singkat, 0,1–0,25 detik: segmen bergeser, menu dan dialog muncul dari asalnya. Mengetik tidak pernah dianimasikan. Setelan "kurangi gerakan" di sistem diikuti, juga saat berubah |
| Huruf dan ikon | Inter dan Phosphor. Font dan ikon Apple tidak boleh dipakai di luar perangkat Apple |
| Warna | Teks minimal 4,5:1 terhadap latarnya dan ikon 3:1, dihitung oleh uji di `theme.rs` |

Navigasi dengan tombol Alt dan isi halaman untuk pembaca layar masuk gelombang 1.

- Huruf untuk Alt sama dengan huruf di Word selama perintahnya ada di Word.
- Pembaca layar mendapat teks sejauh enam halaman di depan dan di belakang kursor, ditambah halaman yang terlihat. Memberikan seluruh dokumen panjang pada setiap ketikan terlalu mahal. Bila halaman-halaman itu penuh sel tabel, lebih dari 600 paragraf, jumlah halamannya dikurangi dengan alasan yang sama.
- Gambar dibacakan sebagai satu langkah kursor yang berisi teks alternatifnya.

## Kanan-ke-kiri

Diputuskan pada 26 Desember 2026.

| Hal | Keputusan |
|---|---|
| Bahasa | Semua yang ditulis dari kanan: aksara Arab (Arab, Persia, Urdu, Jawi, Pegon), Ibrani, Thaana, Suryani |
| Urutan | Kutipan di dokumen biasa dulu, lalu dokumen yang seluruhnya dari kanan. Keduanya dikerjakan |
| Font | Paket lengkap sekitar 5 MB, termasuk khat mushaf |
| Arah saat mengetik | Otomatis di paragraf kosong, menurut huruf pertama. Paragraf berisi tidak berubah sendiri |
| Ayat Al-Qur'an | Dipilih menurut surah dan ayat atau dicari menurut kata, dalam rasm Utsmani dengan beberapa pilihan khat, lengkap dengan rujukannya. Tanpa internet dan tanpa terjemahan |
| Transliterasi | Panel huruf menurut pedoman Arab-Latin Indonesia |
| Ejaan | Arab, Persia, dan Ibrani di tahap akhir, diukur dulu |
| Ukuran lolos | Aturan tertulis (`.docx` dan Unicode) dan perbandingan dengan LibreOffice. Tidak ada pembanding buatan Word, dan itu disebut di hasilnya |

## Ditetapkan tanpa ditanyakan

Pilihan wajar yang diambil selama perencanaan. Semuanya mudah diubah.

- Pintasan keyboard sama dengan Word.
- Ikon dan warna milik sendiri atau berlisensi bebas. Tidak ada logo, ikon, atau font Microsoft.
- Aplikasi tidak menghubungi internet dan tidak mengirim data pemakaian. Satu pengecualian, diputuskan 24 Desember 2026: mencari data sebuah DOI, hanya ketika tombolnya ditekan.
- Ukuran kertas dokumen baru mengikuti wilayah komputer: A4 atau Letter.
- Pemisah section hanya memisahkan, sengaja berbeda dari Word. Memasang pemisah tidak mengubah tampilan teks di atas maupun di bawahnya, dan menghapusnya mengembalikan keadaan semula. Di Word, menghapus pemisah membuat teks di atasnya diam-diam memakai halaman section berikutnya. Di Write, bila halaman kedua section berbeda, aplikasi menyebut bedanya dan bertanya mana yang dipakai. Menghapus pilihan yang melewati pemisah tidak menggabungkan section selama di kedua sisinya masih ada teks; bila yang tersisa hanya teks di satu sisi, halamannya yang bertahan. Teks tempelan yang membawa pemisah juga tidak mengubah halaman di sekitarnya. Bentuk berkasnya tetap sama dengan buatan Word.
- Salinan pemulihan disimpan otomatis di komputer.
- Font pengganti yang sama lebar disertakan. Nama font di dalam file tidak pernah diganti.
- Mode gelap mengikuti desktop, atau dipilih sendiri. Halaman tetap putih seperti di kertas, kecuali "Dark Page" dipilih. Itu hanya cara menampilkan: berkas dan PDF tidak berubah.
- Arah paragraf berganti dengan tombol di Home atau Ctrl+Shift+R. Di Word pintasannya Ctrl dengan Shift kiri atau kanan, tetapi di banyak komputer Linux kombinasi itu mengganti tata letak keyboard.
- Angka atau tanda yang diketik tepat sebelum huruf pertama tidak menahan arah otomatis: "12 " lalu huruf Arab tetap membuat paragrafnya dari kanan. Paragraf yang sudah berisi angka sebelumnya, seperti sel "25.000", tidak berubah.
- Teks Al-Qur'an berasal dari Tanzil Project (rasm Utsmani) dan disimpan byte demi byte. Sumbernya disebut di dialog ayat, dengan tautan ke tanzil.net yang hanya terbuka bila ditekan. Itu syarat lisensinya.
- Ayat tidak diperiksa ejaannya. Rujukannya diperiksa seperti teks biasa, dan nama semua surah dianggap kata yang benar. Setelah disisipkan keduanya menjadi teks dokumen biasa: orang bisa mengubahnya, Write tidak.
- Nama surah di rujukan mengikuti ejaan yang lazim di Indonesia, dengan ‘ untuk ain dan ’ untuk hamzah.
- Khat yang ditawarkan adalah yang ikut di dalam paket, ditambah font mushaf lain yang sudah terpasang di komputer.
- Huruf transliterasi mengikuti Pedoman Transliterasi Arab-Latin 1987 (Menteri Agama dan Menteri Pendidikan dan Kebudayaan), ditambah enam huruf yang dipakai sistem lain. Untuk ain dan hamzah dipakai ʿ dan ʾ (U+02BF dan U+02BE), yang juga dipakai jurnal internasional.
- Pemeriksa ejaan melewati kata yang memuat huruf transliterasi, seperti "Ṣaḥīḥ". Bahasa Indonesia dan Inggris tidak memakai huruf itu, jadi menandainya hanya mengganggu.
- Ukuran antarmuka mengikuti desktop, atau 100 sampai 200 persen. Di jendela kecil ukurannya dibatasi supaya semua tombol tetap terjangkau.
