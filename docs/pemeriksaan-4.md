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

## Tahap 3: kutipan

| Temuan | Sekarang |
| --- | --- |
| Salinan ayat beserta nomornya menemukan ayat lain, atau tidak menemukan apa-apa, bila ayatnya diawali kata yang juga nama surah. Ini terjadi pada 24 ayat | Ditemukan. Nomornya juga menentukan pilihan di antara ayat yang bunyinya sama |
| "2:255,257" ikut memasukkan ayat 256 | Koma berarti ayatnya satu per satu |
| Ejaan yang lazim, seperti "al-mukminun", "lukman", dan "al fajar", tidak menemukan apa pun | Ditemukan, begitu juga nama dengan huruf transliterasi |
| Kata di awal atau akhir ayat dianggap potongan kata, sehingga Al-Ikhlas ayat 1 hampir terakhir untuk "احد" | Ayat yang memuat katanya secara utuh didahulukan |
| Nama surah Ibrahim, Al-Insan, Al-Infitar, dan Al-Insyiqaq di rujukan berhuruf Arab salah hamzahnya | Betul |
| Teks yang diketik setelah ayat memakai khat mushaf dan tidak diperiksa ejaannya, bila kursornya sempat berpindah | Mengikuti teks di sekitar ayat |
| Ayat yang disisipkan di depan atau di tengah judul bab ikut menjadi judul, sehingga masuk daftar isi | Menjadi paragraf biasa, dan judulnya tetap judul |
| Di paragraf yang memulai halaman baru, bismillah, ayat, dan rujukannya masing-masing memulai halaman | Hanya yang paling atas |
| Ayat yang disisipkan di samping gambar masuk ke paragraf gambar itu | Mendapat paragraf sendiri |
| Nama surah bertanda merah, dan bisa membuat paragraf pendek dikira berbahasa Inggris | Dikenal, juga bila rujukannya diketik sendiri |
| Nomor ayat dengan angka Persia atau Urdu digambar di luar lingkarannya | Di dalamnya |
| Kotak ukuran yang dikosongkan menyisipkan ayat berukuran 1 pt | Dialog menyebutkan ukuran yang berlaku |
| Contoh di dialog Font terpotong pada huruf di atas 100 pt | Selalu satu baris, dan mengecil sampai muat. Hanya contoh ayat yang panjang yang boleh terpotong di bawah |
| Huruf ʿ dan ʾ di panel transliterasi tidak terbaca oleh pembaca layar, dan panelnya tidak menunjukkan fokus | Punya nama, dan fokusnya terlihat |

Hasil ukurnya: 1.511 uji otomatis lulus. Dari 1.068 dokumen setelan, 93,9% punya jumlah halaman yang sama
dengan Word dan tidak ada yang memburuk. Sebanyak 10.453 dari 10.573 berkas korpus tersimpan tanpa
kehilangan, sama seperti sebelumnya. Teks Al-Qur'an diuji sama persis dengan berkas dari Tanzil. Dialog ayat
dan panel hurufnya juga dicoba di aplikasi yang berjalan.

### Belum

- Font khat belum ditanam di berkas. Di komputer yang tidak punya fontnya, Word menampilkan ayat dengan
  font lain; teksnya tetap sama. PDF tidak terpengaruh, karena fontnya ikut di dalamnya.
- Salinan yang memuat beberapa ayat sekaligus tidak ditemukan. Ayat pertamanya bisa dicari, lalu ujungnya
  dipilih di kotak "To".
- Teks setelah ayat tanpa kurung dan tanpa nomor memakai khat ayatnya bila kursornya sempat berpindah,
  karena tidak ada tanda di mana ayatnya berakhir.
- Ayat yang disisipkan di dalam kalimat tidak mengubah arah paragrafnya, juga di paragraf kosong.
- Di Indonesia, media yang memuat teks Al-Qur'an memerlukan tanda tashih dari Lajnah Pentashihan Mushaf
  Al-Qur'an (Peraturan Menteri Agama 44/2016). Itu belum diurus, dan perlu diputuskan sebelum rilis.
