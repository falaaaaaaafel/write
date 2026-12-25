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
- Satu kesalahan hanya menghilangkan isian yang salah itu, dan nama entrinya disebut kepada pengguna.
