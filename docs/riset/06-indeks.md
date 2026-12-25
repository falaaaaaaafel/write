# Indeks dan daftar rujukan hukum

Diukur dari field yang tersimpan di 10.573 dokumen nyata: 501 `XE` di 31 dokumen, 33 `INDEX` di 21, 9 `TA` di 5, dan
5 `TOA` di 4. Dua patokan utamanya: dokumen uji docx4j yang enam bentuk indeksnya dihitung Word 365, dan dokumen
OpenOffice 200 halaman dengan 460 tanda.

## Tanda

| Tanda | Bentuk |
|---|---|
| Istilah | ` XE "utama:anak:cucu" `. Titik dua yang bukan pemisah ditulis `\:` |
| Rujukan ke istilah lain | ` XE "Orange" \t "See also Apple" ` |
| Beberapa halaman | ` XE "Grape" \r NamaBookmark ` |
| Nomor halaman tebal atau miring | `\b` dan `\i` |
| Jenis indeks | `\f "b"`. Tanda berjenis hanya masuk indeks dengan jenis yang sama |
| Rujukan hukum | ` TA \l "teks panjang" \s "teks pendek" \c 1 `, dan ` TA \s "teks pendek" ` untuk yang berikutnya |

- Word menerima tanda kutip lengkung sebagai pembatas, seperti di `\f “Syn”`. Karena itu kutip lengkung yang menjadi
  bagian teksnya ditulis `\“`. Bahwa Word membacanya kembali sebagai huruf biasa belum dipastikan dengan Word.
- Lima dokumen menyimpan tandanya sebagai field sederhana (`w:fldSimple`), dan itu dibaca sama. **[DIUKUR]**
- Di dalam daftar apa pun (daftar isi, indeks, daftar pustaka) Write tidak menandai: barisnya berasal dari teks, dan
  tandanya hilang begitu daftarnya ditulis ulang. Di header juga tidak, karena header tidak punya tempat di urutan teks.

## Baris indeks

- Istilah yang hurufnya sama persis menjadi satu. `apple` dan `Apple` tetap dua baris, huruf kecil lebih dulu. **[DIUKUR]**
- Urutannya menurut bahasa: `éclair` sebelum `Egg`, `10 items` sebelum `2 items`. **[DIUKUR]**
- Halaman yang sama ditulis sekali. Halaman berurutan tidak digabung: `1, 2, 3`. Rentang hanya dari `\r`: `2–3`. **[DIUKUR]**
- Tanda yang tebal menebalkan nomor halamannya saja, bukan komanya. Bila satu halaman punya tanda tebal dan biasa,
  nomornya tetap satu.
- Tanda biasa di halaman tempat sebuah rentang dimulai tetap ditulis sekali, di depan rentangnya: `fig, 1, 1–2`.
- Rujukan ke istilah lain selalu di belakang nomor halaman, dipisahkan seperti nomor halaman: `Dog, 3, See Cat`. Tanpa
  nomor halaman, pemisahnya `\e` bila ada, atau titik: `Orange. See also Apple`. Yang sama dua kali ditulis dua kali.
  **[DIUKUR]**
- `\h "A"` memberi baris huruf di depan tiap kelompok. `é` masuk kelompok E, dan tiap angka punya kelompok sendiri.
  **[DIUKUR]**
- `\r` menaruh anak di baris yang sama: `Banana, 2; Green, 2; Yellow, 1`, dan `Melon: Water; Honeydew, 2` bila induknya
  tidak punya halaman. **[DIUKUR]**

## Bentuk di berkas

- Tiap baris satu paragraf berstyle `Index 1` sampai `Index 9`, kepala hurufnya `Index Heading`. Tiap paragraf punya
  perhentian tab kanan bertitik, 10 twip sebelum tepi kolom. **[DIUKUR]**
- Dengan `\c`, barisnya ada di section tersendiri dengan kolom sebanyak itu: section sebelumnya berakhir di paragraf
  sesudah awal field, dan section indeks berakhir di paragraf sebelum akhir field. **[DIUKUR]**
- Word membuat section itu juga untuk `\c "1"`. **[DIUKUR]** Write hanya melakukannya bila teks di sekitarnya
  berkolom lebih dari satu; di teks satu kolom hasilnya sama tanpa section tambahan. Tanpa `\c`, indeksnya mengikuti
  kolom teksnya. Di sel tabel tidak ada kolom, jadi pilihannya tidak ditampilkan.
- Tab di dalam kode, seperti di `\e "→"` untuk nomor halaman rata kanan, ditulis sebagai `<w:tab/>` di antara dua
  `<w:instrText>`, bukan sebagai karakter tab. **[DIUKUR]**
- Daftar rujukan hukum: judul kategori berstyle `TOA Heading`, barisnya `Table of Authorities`, tab bertitik, lalu
  halaman. **[DIUKUR]** `\p` mengganti lima halaman atau lebih dengan "passim".

## Kapan daftarnya ditulis ulang

- Daftar mengikuti tandanya setelah tiap suntingan. Bila tanda terakhirnya dihapus, isinya menjadi kalimat Word:
  `No index entries found.`
- Bila dokumen datang tanpa tanda sama sekali, padahal daftarnya berisi, daftarnya dibiarkan. Program lain kadang
  membuang tandanya, dan barisnya tinggal satu-satunya yang tersisa.
- Bila teks yang memuat rujukan lengkap (`\l`) dihapus dan rujukan pendeknya masih ada, tanda berikutnya menerima teks
  lengkapnya. Tanpa itu perkaranya hilang dari daftar. Apa yang dilakukan Word di sini belum dipastikan.
- Judul kategori yang diganti penulis, misalnya ke bahasa Indonesia, tetap. Judulnya baru diganti bila kategorinya
  diganti.
- Dokumen dengan field `RD` memuat halaman dari dokumen lain, yang tidak dibaca Write. Daftarnya dibiarkan, dan daftar
  baru ditolak dengan pesan yang menyebut sebabnya.
