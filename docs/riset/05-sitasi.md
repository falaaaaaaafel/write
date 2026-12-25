# Sitasi: bentuk simpanan Zotero dan mesin CSL

Tanggal data: 25 Desember 2026. **[DIUKUR]** berarti dihitung dari berkas atau dijalankan di mesin ini.

## Ringkasan

- Write memakai mesin CSL buatan sendiri (`crates/write-cite`), bukan pustaka yang sudah ada.
- Mesin itu lolos 828 dari 845 uji resmi CSL. Pustaka Rust yang tersedia, hayagriva 0.10.1, lolos 517 menurut
  daftarnya sendiri. **[DIUKUR]**
- Di satu dokumen nyata buatan Zotero, 190 dari 190 sitasi hasil Write sama dengan teks yang disimpan Zotero. Dengan
  hayagriva, 52. **[DIUKUR]**
- 2.873 gaya sitasi dan 8.009 nama jurnal yang memakainya disertakan, bisa dipakai tanpa internet.

## Mengapa mesin sendiri

Sitasi disimpan dalam bentuk Zotero supaya bisa diteruskan dari Word. Begitu dokumen disegarkan, Zotero menulis ulang
semua sitasi. Bila hasil Write berbeda, teksnya berubah-ubah tergantung program mana yang terakhir dipakai. Karena itu
hasilnya harus sama, bukan sekadar mirip.

citeproc-js, mesin yang dipakai Zotero, ditulis dalam JavaScript, jadi memakainya berarti menyertakan mesin
JavaScript. Kodenya tidak disalin; dasar mesin Write adalah spesifikasi CSL 1.0.2 dan uji resminya.

## Yang disimpan Zotero di .docx

Diukur dari 7 dokumen nyata, 208 sitasi. **[DIUKUR]**

| Yang disimpan | Bentuknya |
|---|---|
| Satu sitasi | Field ` ADDIN ZOTERO_ITEM CSL_CITATION {json} ` |
| Isi json | `citationID`, `properties` (`formattedCitation`, `plainCitation`, `noteIndex`, kadang `dontUpdate`, `unsorted`), dan `citationItems` |
| Tiap sumber | `uris` di pustaka Zotero, `itemData` (data lengkap sumbernya, CSL-JSON), lalu `locator`, `label`, `prefix`, `suffix`, `suppress-author` bila ada |
| Daftar pustaka | Field ` ADDIN ZOTERO_BIBL {"uncited":[],"omitted":[],"custom":[]} CSL_BIBLIOGRAPHY ` yang membungkus paragraf berstyle `Bibliography` |
| Gaya dan bahasa | Properti `ZOTERO_PREF_1`, `ZOTERO_PREF_2`, … di `docProps/custom.xml`, dipotong per 255 huruf |

- `dontUpdate` berarti teksnya diubah tangan. Teks itu tidak boleh ditimpa.
- Data lama memakai `issued: {"year": 2004}`, bukan `date-parts`.
- Mendeley memakai bentuk json yang sama di dalam field-nya sendiri.

## Uji resmi yang belum lolos

Ada 17, tercatat dengan sebabnya di `crates/write-cite/tests/official-known.txt`. Sebagian besar menguji pesan kesalahan
citeproc-js atau hal yang tidak ada di spesifikasi. Uji resmi dijalankan di CI dari versi yang dikunci. CI gagal
bila ada uji lain yang berhenti lolos. Berkas ujinya tidak disertakan karena tidak punya lisensi.

## Lisensi

Gaya dan bahasa CSL berlisensi CC BY-SA 3.0. Syaratnya: menyebut proyek CSL dengan tautan ke
<https://citationstyles.org/>, dan nama pembuat di dalam tiap gaya tetap ada. Keduanya dipenuhi di
`crates/write-cite/data/README.md`, di README, dan di paket.

## Membaca sumber dari berkas lain

- BibTeX, BibLaTeX, RIS dan CSL-JSON dibaca oleh `crates/write-cite` (`files.rs`, `bib.rs`, `ris.rs`).
- Pembandingnya: uji milik penerjemah BibTeX dan RIS Zotero, yang menyebut masukan dan hasil yang diharapkan.
  BibTeX: 189 dari 206 isian sama. RIS: 745 dari 959; hampir semua selisihnya ada di dua berkas buatan yang isinya
  nama kolom, seperti "Year Date", bukan data. Kodenya dan berkas ujinya tidak disalin. **[DIUKUR]**
- Pustaka `biblatex` 0.12.0 dipakai untuk tanda baca BibTeX dan perintah TeX. Dua hal dikerjakan sendiri karena
  pustaka itu berhenti mendadak: tanggal, dan entri yang saling merujuk berputar. **[DIUKUR]**
- 900.000 berkas yang dirusak secara acak dibaca tanpa ada yang membuat program berhenti. **[DIUKUR]**
- Berkas yang bukan UTF-8 dibaca sebagai Windows-1252. `and others` di BibTeX menjadi "et al.".
- Satu kesalahan hanya menghilangkan isian yang salah itu, dan nama entrinya disebut kepada pengguna.

## Sitasi di dalam Write

- Sitasi dan daftar pustaka adalah field Zotero, jadi dokumennya bisa diteruskan di Word dengan plugin Zotero.
  Sumber yang tidak berasal dari pustaka Zotero mendapat alamat sendiri (`urn:uuid:…`). Zotero lalu memakai data
  yang tertanam di sitasinya. Zotero 9.0.6 mengenali sitasi seperti itu, dan menulis sitasi serta daftar pustakanya
  dengan teks yang sama. **[DIUKUR]**
- Sumber yang belum disitasi disimpan di bagian XML milik dokumen, tidak di teksnya. Zotero dan Word mengabaikannya.
- Sitasi dihitung ulang bila kodenya, gayanya, atau sitasi lain yang memengaruhinya berubah. Teks yang diubah tangan
  (`dontUpdate`) dan sitasi dengan gaya yang tidak dikenal Write tidak ditulis ulang.
- Sitasi di dalam kotak teks ikut dihitung. Letaknya di urutan sitasi adalah letak kotaknya di teks.
- Zotero bisa menyimpan sitasi tanpa data sumbernya (`itemData`). Sitasi seperti itu tidak bisa ditulis ulang, jadi
  teks dan entrinya di daftar pustaka dipertahankan. Hanya nomornya yang ikut berubah.
- Sitasi yang disimpan sebagai bookmark, pilihan lain di Zotero, dibaca sebagai teks biasa. Write tidak menambah
  sitasi berbentuk field di sampingnya.
- Membuka dan menyimpan dokumen tanpa menyuntingnya tidak mengubah satu sitasi pun.
- Di dokumen berisi 1.500 sitasi dan 95 sumber: satu ketikan 3 ms, menambah satu sitasi 0,3 detik, dan pratinjau di
  dialog 0,08 detik. **[DIUKUR]**

## Berbicara dengan Zotero yang terbuka

Zotero menyediakan antarmuka HTTP untuk program pengolah kata di `http://127.0.0.1:23119/connector/document/`.

1. Write mengirim satu perintah ke `execCommand`: `addEditCitation`, `addEditBibliography`, `refresh`, atau
   `setDocPrefs`.
2. Zotero membalas dengan permintaan, misalnya "daftar semua field" atau "tulis teks ini di field itu". Write
   menjawab lewat `respond`, dan Zotero membalas dengan permintaan berikutnya sampai `Document.complete`.
3. Selama itu Write mencatat perubahannya tanpa menyentuh dokumen. Baru di akhir semuanya dipasang sebagai satu
   langkah, jadi satu Ctrl+Z membatalkannya.

- Dokumen tidak bisa disunting selama percakapan berlangsung. Bila pengguna berhenti menunggu, dokumennya tetap seperti
  semula. Percakapannya diteruskan di belakang layar sampai selesai, karena Zotero menolak permintaan berikutnya
  selama satu percakapan masih terbuka.
- Dokumen yang sitasinya disimpan sebagai bookmark tidak bisa dipakai lewat antarmuka ini, dan Write mengatakannya.
- Field baru harus menjawab dengan teks yang tidak kosong. Zotero melepas daftar pustaka yang teksnya kosong, juga
  yang baru saja ia minta. **[DIUKUR]**
- Zotero memberi nomor pada sesinya, dan nomor itu ada di pengaturan dokumen maupun di kode sitasi yang sumbernya
  tidak ada di pustakanya. Nomor yang baru disimpan bersama kode yang baru. Kalau tidak, setiap "Refresh" mengubah semua
  kode itu lagi. Bila hanya nomornya yang berbeda, dokumennya tidak disentuh. **[DIUKUR]**
- Uji otomatisnya memakai tiruan yang mengikuti urutan permintaan di kode sumbernya. Zotero 9.0.6 yang sebenarnya
  dicoba dengan tangan di tahap 9: sitasi baru, menyunting, membatalkan, daftar pustaka, pindah ke gaya catatan kaki,
  menyegarkan dokumen 395 halaman dengan 190 sitasi buatan Word, dan menyegarkan sitasi buatan Write sendiri.

## Internet

Satu-satunya alamat di internet yang dihubungi adalah `https://doi.org/`, dan hanya ketika tombol "Look Up" di dialog
Sources ditekan. Yang dikirim hanya nomor DOI-nya. Jawabannya diuji dengan server tiruan di komputer sendiri.
