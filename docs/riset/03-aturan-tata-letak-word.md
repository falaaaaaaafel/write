# Aturan tata letak dan penyimpanan Microsoft Word, dan cara mengukur kecocokan tanpa Word

Tanggal riset: 23 Desember 2026. Dokumen ini punya dua bagian: **Bagian A** berisi aturan yang bisa langsung dijadikan uji, **Bagian B** berisi hasil pengukuran dan skema nilai untuk menyatakan "cocok dengan Word" tanpa memiliki Word.

## 0. Ringkasan

1. **Acuan terbaik bukan LibreOffice dan bukan metadata .docx, melainkan PDF yang dicetak Word sendiri.** Dua repositori publik memuat pasangan `.docx` + PDF buatan Word: `sverrejb/docxide-pdf` (1.375 pasangan) dan `dolanmiu/docx` (240 pasangan uji kecil, lisensi MIT).
2. **Garis dasar LibreOffice 24.2.7**: jumlah halaman sama dengan yang tercatat Word pada **91 dari 100** dokumen acak (rentang 95%: 83,8–95,2%), dan 90,1% pada seluruh 4.176 dokumen simpanan Word. Untuk dokumen multi-halaman angkanya turun ke **78,5%** (661 dari 842), dan untuk ≥5 halaman ke 58–63%. Terhadap PDF buatan Word pada 264 dokumen nyata: **80,3%**.
3. **Bukti yang ditinggalkan Word di dalam .docx tidak sama kuatnya.** Nomor halaman di daftar isi paling bisa dipercaya (94,2%), posisi `w:lastRenderedPageBreak` di luar tabel cukup baik (91,0%), `Pages` di `app.xml` sedang (88,7%). Jumlah `lastRenderedPageBreak`, cache `NUMPAGES`, dan hitungan kata/karakter tidak layak jadi acuan halaman.
4. **Tabel adalah sumber selisih terbesar.** Pada dokumen multi-halaman yang fontnya tertutup, LibreOffice benar pada 97% dokumen tanpa tabel, tetapi hanya 78% dokumen bertabel.
5. **Caladea bawaan distro tidak semetrik dengan Cambria.** Pada glyph yang saya cek, hanya 47 dari 113 lebar yang sama. Pengganti yang cocok ada: Caladea CF dari proyek Compatifont, juga Intos CF untuk Aptos.
6. **"Sama dengan Word" bukan satu sasaran tunggal.** Word Windows, Word Mac, dan layanan ekspor daring Word bisa memberi tata letak berbeda, dan mode kompatibilitas lama dijadwalkan berubah mulai Desember 2026 (A.17).

### Cara membaca status

| Kode | Arti |
|---|---|
| **S** | Dinyatakan standar ECMA-376 |
| **M** | Dinyatakan Microsoft (catatan implementasi [MS-OI29500], [MS-DOCX], [MS-ODRAWXML]) |
| **D** | Diamati pihak lain, biasanya dengan membandingkan PDF buatan Word |
| **U** | Saya ukur sendiri di sini |
| **?** | Tidak diketahui atau sumber saling bertentangan |

Ada 281 aturan ber-ID di Bagian A. Yang statusnya "D" saja (76 aturan) paling perlu diuji ulang sebelum dianggap pasti.

Bila S dan M berbeda, **ikuti M**: tujuannya cocok dengan Word, bukan dengan standar.

### Singkatan sumber

| Singkatan | Sumber |
|---|---|
| PDF Word | PDF buatan Word yang menyertai `.docx`-nya di korpus (B.3), saya ukur sendiri |
| `P1 §` | ECMA-376 edisi 4 Part 1 (Desember 2012) |
| `P3 §`, `P4 §` | ECMA-376 Part 3 (Markup Compatibility) dan Part 4 (Transitional) |
| `OI §` | [MS-OI29500], versi September 2015 |
| `DOCX §` | [MS-DOCX], versi September 2015; sebagian bagian dicek lewat ringkasan pencarian edisi daring |
| `ODX §` | [MS-ODRAWXML] |
| `DX` | Kode dan catatan `sverrejb/docxide-pdf` @a4f7f499b71e, diuji pengembangnya terhadap PDF Word (terutama ekspor daring dari Word Mac) |
| `DL` | Kode dan catatan uji `dolanmiu/docx` @718264c758f1, folder `scripts/layout-probes`; kode seperti "P1", "Q6b" adalah nama uji di sana. Word 16 Mac desktop |
| `LO` | Kode sumber LibreOffice @b45288a16f14 |
| `D4` | Catatan ukur garis tepi halaman `plutext/docx4j` (CR-101), diukur pengembangnya di Word; kode seperti "wpb06" adalah nama berkas ujinya |

Keterbatasan sumber: edisi spesifikasi yang bisa saya buka adalah edisi lama, dari salinan GitHub, karena learn.microsoft.com dan ecma-international.org diblokir jaringan kerja saya. **Sebelum sebuah aturan M dikunci menjadi uji, cocokkan dulu dengan edisi terbaru.** Klon LibreOffice hanya satu commit, jadi pesan commit tidak terbaca; yang dipakai adalah komentar di kode. Rincian ada di B.8.

Satuan: 20 twip (tw) = 1 pt; 1440 tw = 1 inci; `w:sz` memakai setengah poin; DrawingML memakai EMU (12.700 EMU = 1 pt).

---

# Bagian A. Aturan yang bisa dijadikan uji

## A.0 Ketelitian yang wajar

| ID | Masukan | Hasil yang diharapkan | Sumber | Status |
|---|---|---|---|---|
| UM-01 | PDF dari ekspor daring Word | Garis dasar teks jatuh pada kisi 0,25 pt (1/288 inci). Selisih satu baris di bawah 0,25 pt bukan kesalahan. | DX; cocok dengan 13.312 pasang baris yang saya ukur | D, U |
| UM-02 | PDF dari Word Mac desktop ("Best for printing") | Kisi teks 1/300 inci (4,8 tw). Jarak dua baris hanya teliti sampai kira-kira 5 tw. | DL README | D |
| UM-03 | Mengukur tinggi baris | Ukur puluhan baris lalu ambil rata-rata, jangan dari satu pasang baris. | DL README | D |

## A.1 Urutan penyelesaian gaya

| ID | Masukan | Hasil yang diharapkan | Sumber | Status |
|---|---|---|---|---|
| ST-01 | `docDefaults` sz=20, gaya paragraf sz=24, gaya karakter sz=28, langsung sz=32 | 16 pt. Buang lapisan satu per satu: 14, 12, 10 pt. Urutan: docDefaults → tabel → paragraf → karakter → langsung. | P1 §17.7.2 | S |
| ST-02 | Gaya paragraf dan level penomoran sama-sama mengatur `w:ind` | Standar menaruh penomoran sebelum gaya paragraf. **Word sebaliknya**: gaya paragraf dulu, penomoran sesudahnya. | OI §2.1.227 | M |
| ST-03 | Lanjutan ST-02, bergantung asal `numPr` | (a) `w:ind` langsung di paragraf selalu menang. (b) `numPr` langsung: `ind` level mengalahkan `ind` gaya. (c) `numPr` dari gaya: `ind` pada gaya yang sama atau turunannya menang atas level. (d) `ind` pada gaya induk di atas gaya pemilik `numPr` kalah dari level. | DX `src/docx/paragraph.rs` 783–791; LO `DomainMapper_Impl.cxx` ±1755–1790 (sepakat) | D |
| ST-04 | Gaya `hanging=543`, langsung `left=281 firstLine=0` | Baris pertama mulai di 281 tw. `firstLine` dan `hanging` adalah satu nilai: salah satu yang langsung menghapus keduanya dari gaya. | DX `paragraph.rs` | D |
| ST-05 | Gaya paragraf `b=1` dan gaya karakter `b=1` | Tidak tebal. Properti toggle (`b bCs i iCs caps smallCaps strike outline shadow emboss imprint vanish`) saling membalik antara gaya paragraf dan karakter. | P1 §17.7.3 | S |
| ST-06 | ST-05 ditambah `b=1` langsung di run | Tebal. Format langsung mutlak, tidak ikut membalik. | P1 §17.7.3 | S |
| ST-07 | Gaya tabel `b=1` dan gaya paragraf `b=1` | **Tebal.** Di gaya tabel dan gaya paragraf, Word menyetel ulang nilai, bukan membalik seperti kata standar. | OI §2.1.244(b), §2.1.256(a) | M |
| ST-08 | `docDefaults` memuat toggle bernilai benar | Hasil akhir benar hanya bila jumlah level gaya yang bernilai salah genap. | OI §2.1.228 | M |
| ST-09 | Tabel dengan semua format bersyarat aktif | Urutan penerapan: seluruh tabel → pita baris → pita kolom → kolom pertama/terakhir → baris pertama/terakhir → sel sudut. Yang belakangan menang. | OI §2.1.250 | M |
| ST-10 | Sel sudut diformat, tetapi hanya `firstRow` aktif di `tblLook` | Format sudut **tidak** dipakai. Baris dan kolom terkait harus sama-sama aktif. | OI §2.1.244(a) | M |
| ST-11 | `tblLook` tidak ada | Anggap 0x04A0 (baris pertama, kolom pertama, pita baris). | OI §2.1.158 | M |
| ST-11b | Gaya tabel tanpa `tblStyleRowBandSize` | Word menganggap 0, artinya format pita baris **tidak** dipakai (standar: 1). | OI §2.1.251 | M |
| ST-12 | `noWrap`, `tcMar`, atau `vAlign` di format bersyarat | Berlaku untuk seluruh baris, bukan hanya sel yang cocok. | OI §2.1.252 | M |
| ST-13 | Run dengan huruf Latin, Ibrani, dan Han; `rFonts` keempat slot berbeda | `cs`/`rtl` → slot `cs`; Basic Latin → `ascii`; Yunani, Kiril, dan tanda baca umum → `hAnsi`, kecuali `hint=eastAsia`; Han → `eastAsia`. Tabel lengkap per blok Unicode ada di sumber. | OI §2.1.87 | M |
| ST-14 | `asciiTheme` dan `ascii` sama-sama ada | Font tema menang. Huruf tema dipilih menurut `w:themeFontLang`. | P1 §17.3.2.26; OI §2.1.421 | S, M |
| ST-15 | `w:color` memuat `themeShade` dan `themeTint` | `themeTint` yang dipakai. Perhitungannya di ruang HSL, bukan RGB. Contoh: accent2 `C0504D` dengan shade `BF` → `943634`. | OI §2.1.71 | M |
| ST-16 | Dua gaya saling menunjuk lewat `w:link` secara tidak konsisten | Tautan terakhir menang, lalu dibuat dua arah. | OI §2.1.233 | M |
| ST-17 | `latentStyles` tanpa `count` | Berlaku untuk semua gaya laten. `uiPriority` bawaan 0. | OI §2.1.232 | M |
| ST-18 | Properti anak pada `NoList`, `DefaultParagraphFont`, atau `TableNormal` | Diabaikan. | OI §2.1.240 | M |
| ST-19 | Dokumen dengan lebih dari 4.079 gaya, `styleId` lebih dari 253 karakter, atau `basedOn` melingkar | Word menolak membuka dokumen dengan gaya sebanyak itu; dua lainnya melanggar syaratnya. Jangan pernah menulisnya. | OI §2.1.231 dan sekitarnya | M |
| ST-20 | Gaya `heading 3` tanpa `outlineLvl` | Level kerangka tetap 3; untuk Heading 1–9 Word memaksanya. | OI §2.1.50 | M |
| ST-21 | Tidak ada font maupun ukuran di `docDefaults` | Times New Roman 10 pt. | DL IM3 | D |
| ST-22 | `overrideTableStyleFontSizeAndJustification` ada atau tidak | Mengatur apakah ukuran huruf dan perataan gaya paragraf boleh mengalahkan gaya tabel. Pada uji mode 15 hasilnya sama dengan dan tanpa setelan ini. Dampaknya di mode lain belum teruji. | DOCX §2.3.1; DL CS1 | M, D |
| ST-23 | Berkas tanpa bagian `styles.xml` sama sekali | Word memakai gaya dokumen barunya sendiri: Aptos 12 pt, `after` 8 pt, spasi 1,16. Berbeda dengan ST-21, yang bagian gayanya ada tetapi kosong. | PDF Word (kelompok `cases`) | U |
| ST-24 | `styles.xml` tanpa elemen `pPrDefault`, dengan atau tanpa `docDefaults` (yang kosong tetap dihitung ada) | Word memakai jarak bawaannya sendiri: `after` 8 pt (160), spasi 1,158 (278). Spasinya terukur 1,1587–1,1595 pada sembilan dokumen buatan pustaka lain, 10 dan 12 pt. | PDF Word Mac | U |
| ST-25 | `xml:space="preserve"` di elemen akar bagian (`w:document`), bukan di `w:t` | Berlaku untuk semua `w:t` di bagian itu, juga di dalam kotak teks: spasi di awal dan akhirnya tetap dihitung. | PDF Word (f999eb0cd4) | U |

## A.2 Tinggi baris

Rumus yang saya cek sendiri terhadap 264 PDF buatan Word:

```
kotak_win  = usWinAscent + usWinDescent
kotak_hhea = hhea.ascender − hhea.descender + hhea.lineGap
USE_TYPO_METRICS menyala : tinggi = sTypoAscender − sTypoDescender + sTypoLineGap
selain itu               : tinggi = kotak_win + max(0, kotak_hhea − kotak_win)
tinggi_baris_pt          = tinggi / unitsPerEm × ukuran_huruf
```

| ID | Masukan | Hasil yang diharapkan | Sumber | Status |
|---|---|---|---|---|
| LH-01 | Arial 10, spasi tunggal | 11,50 pt (kotak win saja hanya 11,17; jarak luar ikut dihitung) | DX `src/fonts/embed.rs`; terukur 11,5 | D, U |
| LH-02 | Times New Roman 12, spasi tunggal | 13,79 pt (terukur 13,75 karena kisi 0,25) | sama | D, U |
| LH-03 | Calibri 11, spasi tunggal | 13,43 pt (terukur selang-seling 13,25 dan 13,50) | sama | D, U |
| LH-04 | Aptos 12, `line=278` | 16,97 pt (terukur 17,0). Metrik win akan memberi 17,86, jadi bit `USE_TYPO_METRICS` memang dihormati. | sama | D, U |
| LH-05 | Font yang kotak win-nya lebih tinggi daripada kotak hhea+lineGap: Corbel, Book Antiqua | **Bertentangan.** Rumus DX memakai kotak win. DL mendapati Word Mac desktop memakai hhea, sehingga baris lebih pendek. Perilaku Windows tidak diketahui. | DX; DL FH1–FH16 | ? |
| LH-06 | Font Asia Timur (yang punya halaman kode Jepang, Tionghoa, atau Korea) | Tinggi 1,3 × kotak hhea, tambahannya dibagi dua di atas dan di bawah. LibreOffice memakai 1,27. Tinggi font yang tidak ada di komputer diambil dari tabel di `fonts.rs`. | DX; LO `itrform2.cxx` ±881; PDF Word | U |
| LH-07 | `lineRule=auto`, `line=276` | Pengali 276/240 = 1,15 dari tinggi tunggal. | P1 §17.3.1.33; puncak pengukuran di 1,00; 1,08; 1,15; 1,5; 2,0 | S, U |
| LH-08 | Baris campuran Verdana 12 + Courier New 12 | Ascent tertinggi dan descent terdalam boleh berasal dari run berbeda: 15,67 pt tunggal; 17,86 pada 1,15; 30,25 pada 2,0. Tambahan pengali dihitung dari run tertinggi, bukan dari kotak gabungan. | DX; DL MH1 | D |
| LH-09 | `lineRule=exact` | Tinggi tepat; garis dasar di 80% tinggi dari atas; huruf boleh terpotong. | DX; DL ST4a | D |
| LH-10 | `lineRule=atLeast` lebih besar dari tinggi huruf | Kelebihan ruang diletakkan di atas teks. | DX | D |
| LH-11 | Superskrip atau subskrip lewat `vertAlign` | Baris tidak bertambah tinggi. `w:position` berbeda: teks yang dinaikkan bisa menambah tinggi. | DX; DL RF1–RF8 | D |
| LH-12 | `docGrid type="lines" linePitch=360` | Tinggi baris dibulatkan ke kelipatan 18 pt, kecuali `snapToGrid=0`. Teks berada di tengah seluruh ruang barisnya, termasuk ruang dari pengali spasi. Bila `type` tidak ada, **kisi tidak berlaku** walau `linePitch` tertulis. | P1 §17.6.5; PDF Word | S, U |
| LH-13 | LH-12 di dalam sel tabel | Tidak berlaku, kecuali `adjustLineHeightInTable` ada di `compat`; mode 15 pun mengikutinya. | P1 §17.6.5, §17.15.3.1; PDF Word | S, U |
| LH-14 | `line` di bawah 240 pada baris pertama paragraf | Baris pertama ikut menyusut. | LO | D |
| LH-15 | `suppressTopSpacing`, baris `atLeast` X pt di puncak halaman | X − 9,6 pt dihilangkan dari atas baris itu. | DL ST1–ST15 | D |
| LH-16 | Baris berisi huruf, juga tab, spasi, atau tanda paragraf yang fontnya lebih besar | Hanya huruf (dan gambar) yang menentukan tinggi baris. Tab, spasi, dan tanda paragraf baru dihitung bila barisnya tidak berisi huruf. Di baris terakhir paragraf yang tidak berisi huruf, tanda paragraflah yang menentukan, bukan tab atau spasinya. | PDF Word (`school_meal_assistance_faq`, `vaccines_history_chapter`, `advocacy_initiative_newsletter_2013`) | U |
| LH-17 | `smallCaps` | Tinggi baris tetap setinggi ukuran huruf penuh, walau huruf kecilnya digambar lebih kecil. | PDF Word (`italian_project_proposal`) | U |
| LH-18 | Nomor atau bulatan daftar yang fontnya lebih tinggi daripada teksnya | Menambah tinggi baris hanya di **atas** garis dasar. Bagian bawah barisnya tetap milik teks: bulatan `o` dari Courier New di samping Arial 10 pt tidak mengubah tinggi baris. | PDF Word (Courier New, Symbol, dan Calibri di samping Arial; Times dan Verdana) | U |

Yang sering salah dibaca: 3.370 dari 4.176 dokumen dalam pul saya memuat elemen `docGrid`, tetapi hanya **183** yang `type`-nya benar-benar mengaktifkan kisi baris (**U**).

## A.3 Jarak antarparagraf

| ID | Masukan | Hasil yang diharapkan | Sumber | Status |
|---|---|---|---|---|
| SP-01 | `after=240` diikuti `before=80` | 12 pt: diambil yang terbesar, tidak dijumlahkan. Tepatnya: `after` paragraf atas, ditambah selisihnya bila `before` paragraf bawah lebih besar. | P1 §17.3.1.33 | S |
| SP-02 | Gaya sama; paragraf 1 `after=200` + `contextualSpacing`; paragraf 2 `before=240` tanpa itu | 2 pt. Yang dibuang hanya bagian milik paragraf ber-`contextualSpacing`. LibreOffice memberi hasil lain pada kasus serupa (200/400: Word 200, LibreOffice 400). | P1 §17.3.1.9; DL P1, Q1 | S, D |
| SP-03 | `beforeLines` dan `before` sama-sama ada | `beforeLines` menang. `beforeAutospacing` mengalahkan keduanya. | P1 §17.3.1.33 | S |
| SP-04 | `beforeAutospacing`/`afterAutospacing` menyala | 14 pt. Nol di atas paragraf pertama dokumen, sel, atau kepala halaman; nol di bawah paragraf terakhir sel; nol antara dua paragraf daftar yang sama. | DL TX6a–c, LI12, A0, A1, A3 | D |
| SP-05 | SP-04 + `doNotUseHTMLParagraphAutoSpacing` | Nilai tetap: 5 pt sebelum, 10 pt sesudah. | P4 §14.7.3.15 | S |
| SP-06 | Paragraf dengan `before` jatuh di puncak halaman karena halaman penuh | `before` dibuang. Paragraf pertama dokumen tetap memakainya. | DX; DL P0 | D |
| SP-07 | Mode 15; `pageBreakBefore` atau `<w:br w:type="page"/>` di awal, `before=480` | `before` dibuang. | DX; DL | D |
| SP-08 | Mode <15; `pageBreakBefore`, `before` 48 pt, paragraf sebelumnya `after` 24 pt | Tersisa 24 pt (48 bila `after` sebelumnya 0). Sesudah `<w:br w:type="page"/>`, `before` dibuang seperti di mode 15. | DX; PDF Word (1ec984c384, 7b8a36fc9d, 813771d860) | D, U |
| SP-09 | Paragraf pertama bagian baru `before=1440`; paragraf kosong penutup bagian lama `after=200` | 1240 tw di puncak halaman baru. | DL Q2c, U7a | D |
| SP-10 | `<w:br w:type="page"/>` tepat di puncak halaman | Selalu maju, jadi bisa menghasilkan halaman kosong. `pageBreakBefore` di puncak halaman tidak menambah halaman. | DX | D |
| SP-11 | Pemisah halaman di akhir paragraf tanpa teks sesudahnya | Tanda paragraf tetap di halaman lama, kecuali `splitPgBreakAndParaMark` menyala. Pemisah kolom berbeda (SC-11). | P4 §14.7.3.38 | S |
| SP-12 | Dua paragraf berbingkai sama | Bingkai menyatu bila keempat garis dan indentasinya sama; `between` boleh berbeda, dan yang dipakai milik paragraf atas. Di sambungannya garis atas dan bawah tidak digambar; bila ada `between`, garis itu digambar di sana dan menempati tebalnya ditambah `space`-nya. Ruang bingkai bawah baris terakhir harus ikut muat di halaman. | P1 §17.3.1; DL TX5, B4a; PDF Word (`run-borders`, kelompok `cases`) | S, D, U |
| SP-13 | Paragraf tepat di atas atau di bawah tabel | Paragraf ber-`contextualSpacing` tidak memakai `after`-nya bila paragraf pertama di tabel itu bergaya sama; ruang untuk garis tepi bawahnya tetap ada. `beforeAutospacing` di bawah tabel tetap 14 pt, tidak nol seperti di puncak sel. | PDF Word (3a5ed45f0d, 16ad37e660, 65c088a664; 6ef1820785) | U |

## A.4 Pemisahan baris, perataan, tab, pemenggalan, kerning

Word tidak memakai UAX 14 apa adanya. Aturan di bawah adalah penyimpangan yang sudah diamati; di luar itu UAX 14 adalah titik awal yang wajar.

| ID | Masukan | Hasil yang diharapkan | Sumber | Status |
|---|---|---|---|---|
| LB-01 | `dan/atau` di tepi baris | Tidak dipisah setelah `/`. | DX `src/pdf/layout.rs` | D |
| LB-02 | URL panjang di tepi baris | Pisah setelah tanda hubung, atau dipotong di margin. Dari 102 ujung baris URL, hanya 2 yang setelah `/`. | DX | D |
| LB-03 | `A-1`, `kata-kata` | Boleh pisah setelah tanda hubung, termasuk sebelum angka (UAX 14 melarang yang ini). | DX | D |
| LB-04 | `)(` dan `.(` tanpa spasi | Tidak dipisah di antaranya. | DX | D |
| LB-05 | Spasi diikuti tanda baca penutup | Boleh dipisah setelah spasi mana pun, juga sebelum tanda baca penutup. | DX | D |
| LB-06 | Spasi di ujung baris | Boleh melewati margin kanan tanpa memaksa baris baru. | DX | D |
| LB-07 | Kata lebih panjang daripada baris | Dipotong per karakter di margin. | DX; DL KE7 | D |
| LB-08 | Teks Jepang/Tionghoa, `kinsoku` menyala | Karakter terlarang di awal dan akhir baris mengikuti daftar Word per bahasa. Kana kecil dan tanda panjang boleh mengawali baris, kecuali aturan ketat dipakai. | OI §2.1.46, §2.1.407–408; DL EA4–EA6 | M, D |
| LB-09 | LB-08 pada mode 12 | Teks Asia Timur hanya dipisah di spasi (mode ≥14 di antara ideograf). | DX; DL CN10 | D |
| JU-01 | Rata kiri-kanan, mode 15, kata terakhir sedikit terlalu panjang | Spasi boleh menyusut sampai 75% lebar normal untuk menahan kata itu di baris. Aturan ini plus syarat titik tengah kata berada di dalam margin mereproduksi 94,6% dari 14.122 keputusan. | DX | D |
| JU-02 | JU-01 pada mode ≤14 | Tidak ada penyusutan; kata turun ke baris berikut. | DX; DL CM1 | D |
| JU-03 | Baris terakhir paragraf rata kiri-kanan, atau baris yang berakhir `<w:br/>` | Baris terakhir tidak direntangkan. Baris sebelum `<w:br/>` direntangkan, kecuali `doNotExpandShiftReturn`. | P1 §17.15.3.5; DL | S, D |
| TB-01 | Tidak ada tab khusus | Tab bawaan setiap 720 tw (`defaultTabStop`), dihitung dari margin teks. | P1 §17.15.1.25 | S |
| TB-02 | Tab di gaya, `val="clear"` di paragraf | Tab bersifat menumpuk antargaya; `clear` menghapus satu posisi. | P1 §17.3.1.37–38 | S |
| TB-03 | `hanging=360`, satu tab di awal | Teks berhenti di indentasi kiri: indentasi gantung bertindak sebagai tab tersirat (kecuali `noTabHangInd`). | P1 §17.3.1.38; P4 §14.7.3.31 | S |
| TB-04 | Tab kiri melewati margin kanan | Mode 15: teks turun ke baris berikut. Mode ≤14: teks tetap di baris, keluar margin. | DX; DL TA8, CN5 | D |
| TB-05 | Tab kanan/tengah/desimal melewati indentasi kanan | Selama masih di dalam margin, tab itu tetap dipakai dan teks sesudahnya boleh sampai ke situ (nomor halaman daftar isi). Melewati margin, mode 15 menjepitnya ke margin; mode ≤14 memakainya apa adanya. | PDF Word; DX; DL TA3–TA7 | U, D |
| TB-06 | Tab desimal, teks tanpa pemisah desimal | Rata setelah digit terakhir. | OI §2.1.548 | M |
| TB-07 | `w:ptab` | Dihitung terhadap kotak margin, bukan tab paragraf. | DX | D |
| TB-08 | Tab dengan `leader` | Tanda pengisi digambar dengan font, ukuran, dan warna run tab itu. Jaraknya sama dengan lebar tandanya pada kisi ¼ pt (dibulatkan ke atas mulai 0,46 langkah). Tempatnya kelipatan jarak itu, dihitung dari tepi kiri **halaman**, dan hanya tempat yang utuh di dalam ruang tab yang terisi; karena itu titik antarbaris sejajar, dan tidak menempel ke teks di kedua ujungnya. `heavy` tampak sama dengan `underscore`. | PDF Word `cases/tab-leader-fill`; DX | U, D |
| TB-09 | `<w:tab w:val="bar"/>` | Bukan tempat berhenti, melainkan garis tegak di setiap baris paragraf itu. Tebalnya belum terukur: tidak ada PDF Word di korpus yang memuatnya. Write memakai 0,5 pt. | P1 §17.3.1.37 | S, ? |
| TB-10 | Mode 15; teks rata kanan pada tab yang tepat di margin, lalu satu tab lagi | Tab itu tidak punya tempat, jadi turun ke baris berikut **bersama kata di depannya**. Deretan tab patah dengan cara yang sama: yang turun dua tab terakhir. | PDF Word (b1eac08c1e) | U |
| HY-01 | `autoHyphenation` tidak ada | Tanpa pemenggalan. | P1 §17.15.1.10 | S |
| HY-02 | `autoHyphenation` menyala, tanpa `hyphenationZone` | **Bertentangan.** Standar: zona 360 tw. Microsoft: bergantung bahasa sistem operasi. Uji mode 15: zona tidak dipakai sama sekali; Word memenggal bila potongan dua huruf muat, dan kata empat huruf dibiarkan utuh. | P1 §17.15.1.53; OI §2.1.405; DL HY1–HY13 | ? |
| HY-03 | Run dengan `noProof` | Tidak dipenggal. | OI §2.1.84 | M |
| HY-04 | Baris terakhir halaman berakhir tanda penggal | Dipindah atau tidak, bergantung `allowHyphenationAtTrackBottom` dan `useWord2013TrackBottomHyphenation`. | DOCX §2.3.7–2.3.8 (dibaca lewat ringkasan pencarian) | M |
| KE-01 | `w:kern` tidak ada di mana pun | Tanpa kerning. | P1 §17.3.2.19 | S |
| KE-02 | `w:kern=28`, teks 12 pt | Tanpa kerning, karena 28 setengah poin = 14 pt lebih besar dari ukuran huruf. | P1 §17.3.2.19 | S |
| KE-03 | Dokumen Word baru: `kern=2` di `docDefaults` | Kerning aktif untuk semua ukuran, jadi lebar baris bergantung pada tabel kerning font. Dalam pul saya 716 dari 4.172 dokumen begini, 536 di antaranya juga menyalakan ligatur. | dihitung skrip | U |
| KE-04 | `smallCaps`, 12 pt | Huruf kecil digambar sebagai kapital 80%, dibulatkan ke setengah poin. | DX | D |

**Tidak diketahui:** kamus dan pola pemenggalan Word per bahasa, termasuk Indonesia. Tidak ada sumber terbuka yang memuatnya.

### Teks dari kanan ke kiri

Tidak ada PDF buatan Word dari dokumen kanan-ke-kiri di korpus. Baris yang bersumber "Write" adalah pilihan Write, bukan perilaku Word yang teramati.

| ID | Masukan | Hasil yang diharapkan | Sumber | Status |
|---|---|---|---|---|
| RL-01 | Font yang tidak punya semua huruf sebuah kata (Urdu, Jawi, Pegon, harakat) | Seluruh kata digambar dengan satu font yang punya semuanya, supaya hurufnya tetap bersambung. Tanda di sampingnya (kurung, koma, kurung ayat) dicari sendiri dan tidak ikut membawa katanya. | Write | ? |
| RL-02 | Font Word yang tidak ada di komputer, untuk aksara Arab dan Ibrani | Digambar dengan pengganti menurut nama fontnya: selebar aslinya bila ada, selain itu yang bentuknya paling dekat. Untuk tanda lain font-font itu dipakai paling akhir. Font yang diminta tetap memberi yang ia punya, juga spasi dan angka. | Write | ? |
| RL-03 | Arial 7.06, Times New Roman 7.12, Calibri 6.27, Courier New 6.95 | Lebar huruf Arab dan Ibrani sama dengan aslinya. | Compatifont @770afe0ccbc4 | D |
| RL-04 | Satu kata Arab yang sebagian hurufnya berbeda warna atau tebalnya | Bentuk huruf tetap bersambung melewati batas run. Tab, akhir baris, gambar, dan label daftar memutusnya. | Unicode 9.2 | S |
| RL-05 | Teks dengan aksara bersambung (Arab, Suryani) | Fitur `kern` dan `curs` font selalu dipakai, juga tanpa `w:kern`, karena di sejumlah font keduanya menyambung hurufnya. Angka dan tanda di sampingnya mengikuti KE-01. | Write | ? |
| RL-06 | Daftar font | Font kanan-ke-kiri yang disertakan ditawarkan dengan namanya sendiri. Font pengganti tidak. | Write | ? |
| RL-07 | Spasi dan tanda baca di run `w:rtl` | Berjalan dari kanan ke kiri, juga di samping huruf Latin. Angka dan pemisah di dalam angka tidak ikut dibalik. | P1 §17.3.2.30 | S |
| RL-08 | Run dengan `w:rtl` atau `w:cs` | Tebal, miring, ukuran, dan bahasa diambil dari `bCs`, `iCs`, `szCs`, dan `lang w:bidi`. Yang menentukan adalah run-nya, bukan hurufnya. Tanpa `szCs` dipakai `sz`. Semua karakternya memakai font `cs`. Huruf yang run-nya tidak bertanda memakai font `ascii` (ST-13). | MS-OI29500 2.1.67–2.1.98 | S |
| RL-09 | Huruf kanan-ke-kiri yang diketik, ditempel, diganti, atau menjadi teks link | Run-nya diberi `w:rtl` dan bahasanya. Spasi dan tanda di sampingnya ikut, kecuali arahnya sudah dipilih orang. Di antara huruf yang tidak bertanda, huruf baru juga tidak bertanda. Akhir paragraf baru, yang menentukan nomor daftarnya, mengikuti arah paragrafnya. | Write | ? |
| RL-10 | Huruf pertama di paragraf kosong, atau tanda yang hanya ada di aksara Arab | Menentukan `w:bidi` paragraf itu, juga bila angka atau tanda diketik tepat sebelumnya. Satu Undo mengembalikan arahnya; hurufnya tetap. Arah yang dipilih orang tidak berubah sendiri. Seperti di Word, teks yang rata ke satu sisi menjadi rata ke sisi awal barisnya setiap kali arahnya berganti. | Write | ? |
| RL-11 | Font tema `majorBidi` dan `minorBidi` | Diambil dari `a:font` tema untuk aksara bahasa di `w:themeFontLang w:bidi`. Bila tema tidak punya, dipakai `a:cs`. Tanpa bahasa, Word memakai bahasa pemasangan Office; Write memakai aksara Arab. | P1 §17.15.1.88 | S |
| RL-12 | Kursor di batas dua arah | Punya dua tempat di satu baris. Kursor berada di samping huruf yang baru diketik, dihapus sesudahnya, dilewati, atau diklik. Klik di luar teks sebuah baris berarti awal atau akhir baris itu, begitu juga Home dan End. | Write | ? |
| RL-13 | Harakat | Backspace menghapus satu harakat. Delete menghapus huruf bersama harakatnya. Tombol panah melewati keduanya sekaligus. | Write | ? |
| RL-14 | Teks Al-Qur'an ejaan Uthmani | Font mushaf menggambar semua tandanya, juga yang jarang. Tanda akhir ayat (U+06DD) digambar satu font dengan angka Arab, Persia, atau Urdu sesudahnya, supaya angkanya masuk ke lingkarannya. | Unicode 9.2 | S |

**Tidak diketahui:** tinggi baris Traditional Arabic, Simplified Arabic, Arabic Typesetting, Sakkal Majalla, David, dan font kanan-ke-kiri lain milik Word. Untuk font itu dipakai tinggi baris font Latin penggantinya.

## A.5 Paginasi paragraf

| ID | Masukan | Hasil yang diharapkan | Sumber | Status |
|---|---|---|---|---|
| PG-01 | `widowControl` tidak disebut di mana pun | **Menyala.** Minimal dua baris di tiap sisi halaman. | P1 §17.3.1.44 | S |
| PG-02 | Paragraf 3 baris, kontrol janda-yatim menyala, hanya 2 baris muat | Seluruh paragraf pindah; paragraf 3 baris tidak pernah terbelah. | DX | D |
| PG-03 | `keepNext` pada judul, baris pertama paragraf berikut tidak muat | Judul ikut pindah. Yang perlu muat dari paragraf berikut: 1 baris; atau 2 baris (semua bila ≤3 baris) dengan kontrol janda-yatim. | P1 §17.3.1.15; DX | S, D |
| PG-04 | Rantai beberapa paragraf `keepNext` | Seluruh rantai pindah bersama. Rantai putus pada paragraf yang boleh terbelah, dan pada pemisah halaman eksplisit. | DX | D |
| PG-05 | Rantai `keepNext` lebih panjang dari satu halaman | Mulai di halaman baru, lalu tiap paragraf hanya terikat ke paragraf sesudahnya. | DX | D |
| PG-06 | `keepNext` sebelum tabel | Terikat ke baris pertama tabel. | DX | D |
| PG-07 | `keepLines` pada paragraf lebih tinggi dari kolom, bagian multi-kolom | Word menaruhnya hanya di kolom pertama tiap halaman; LibreOffice membaginya ke semua kolom. | DL K1–K5, SP12 | D |
| PG-08 | `pageBreakBefore` bersama `keepNext` di paragraf sebelumnya | `pageBreakBefore` menang. | P1 §17.3.1.23 | S |
| PG-09 | Baris terakhir halaman, spasi pengali 1,15 atau 2,0 | Yang harus muat hanya tinggi teksnya; ruang tambahan pengali boleh melewati margin bawah. Contoh: 26 baris × 544,09 tw di halaman 13.958 tw tetap 26 baris. | DX; DL MH1c | D |
| PG-10 | PG-09, tetapi di atas area catatan kaki, dalam baris tabel yang terbelah, atau spasi `atLeast`/`exact` | Kelonggaran itu tidak berlaku. Di atas catatan kaki, spasi sesudah paragraf (`after`) pun harus muat, padahal di dasar halaman tanpa catatan spasi itu boleh hilang. Untuk paragraf yang memuat rujukannya sendiri aturan ini disimpulkan, belum terukur. | PDF Word (PB7e, untuk catatan kaki; `uk_commercial_lease_template` dan `case82`, untuk `after`); DX; DL SR1–SR3 | U, D |
| PG-11 | `widowControl` atau `keepLines` di sel tabel | **Bertentangan.** Microsoft: Word mengabaikannya di tabel. DL (Word 16 Mac): keduanya dihormati di baris yang terbelah. DX: `keepLines` dihormati di mode 15, tidak di mode 14. Uji per mode. | OI §2.1.45, §2.1.65; DL Q3; DX | ? |
| PG-12 | `vAlign=both` pada bagian | Hanya merentangkan halaman yang penuh. | DX | D |
| PG-13 | `vAlign=center` | `after` paragraf terakhir ikut dihitung dalam blok yang ditengahkan. | DX | D |
| PG-14 | Baris terakhir halaman melebihi margin bawah sedikit sekali | Kelebihan 0,05 pt sudah memindahkannya. Pembulatan yang boleh diabaikan di bawah 0,02 pt. | PDF Word, 1.375 dokumen | U |
| PG-15 | Rantai `keepNext` yang memuat paragraf panjang | Rantai boleh terbelah **di dalam** paragrafnya yang terakhir yang masih bisa dibelah: minimal dua baris tertinggal, dan minimal dua baris terakhirnya ikut pindah bersama paragraf berikutnya. `keepLines` mencegahnya. Baru bila tidak ada paragraf seperti itu, seluruh rantai pindah (PG-04). | PDF Word (`carbon_farming_initiative_rule`, halaman 17) | U |
| PG-16 | Baris yang hanya memuat pemisah halaman jatuh tepat di bawah halaman yang penuh | Tidak perlu tempat, jadi tidak menimbulkan halaman kosong, bila di paragraf itu masih ada teks sesudahnya, atau di mode <15. Di mode 15 paragraf yang isinya hanya pemisah halaman tetap pindah, sehingga ada satu halaman kosong. | PDF Word (2b731c913c, 3bea84268c, fe30a2695f; 24b9811b05) | U |

## A.6 Catatan kaki dan catatan akhir

| ID | Masukan | Hasil yang diharapkan | Sumber | Status |
|---|---|---|---|---|
| FN-01 | Rujukan di baris terakhir halaman | Catatan mulai di halaman yang memuat baris rujukan, dan ruangnya mengurangi ruang isi halaman itu, sama banyak di semua kolomnya. Di baris tabel yang terbelah, catatan ikut potongan yang memuat rujukannya. | PDF Word (`word-watertight-notes`, FN3); DX | U |
| FN-02 | Catatan yang tidak muat seluruhnya | Terbelah: sebanyak mungkin baris catatan di halaman rujukan, dengan `widowControl` dan `keepLines` seperti di isi. Sisanya di dasar halaman berikut, di bawah garis lanjutan. Selama masih ada sisa yang tidak muat, halaman-halaman itu **hanya** berisi catatan; isi berlanjut di halaman tempat catatan itu habis. | PDF Word (`word-notes-across-pages`, NP1, FN5) | U |
| FN-03 | Paragraf dengan rujukan di dekat dasar halaman | Baris bertambah selama semua catatannya muat utuh. Bila tidak, dipakai jumlah baris terkecil yang sah yang memuat rujukan berikut, asal catatannya bisa mulai di sini; sesudah catatan yang terbelah tidak ada baris lain kecuali yang diminta PG-01. Bila catatan tidak bisa mulai, baris rujukan pindah bersama catatannya, dan halaman ini diisi tanpa menyisihkan ruang untuknya. | PDF Word (NT6b, NT21, U2a–h) | U |
| FN-04 | Pemisah catatan | Paragraf pemisah di `footnotes.xml`/`endnotes.xml` hanya dipakai bila **disebut di `settings.xml`** (`footnotePr/footnote`, `endnotePr/endnote`). Bila tidak disebut, Word memakai miliknya sendiri: satu baris font bawaan dokumen tanpa jarak, dengan garis 144 pt. Garis lanjutan catatan akhir bawaan selebar kolom. | PDF Word (CE1–CE5, NE7) | U |
| FN-05 | Catatan dengan `keepLines` yang tidak muat | Rujukan pindah ke halaman baru bersama catatannya. Bila di halaman kosong pun tidak muat, rujukan tetap di sana, halaman itu diisi teks sampai penuh, dan catatan mulai di halaman berikut. Catatan lain yang dirujuk sesudahnya ikut antre di belakangnya. | PDF Word (NP2, FN6–FN8, NT8b, NT9a–d) | U |
| FN-06 | Catatan di bagian multi-kolom | Memakai kolom dari bagian **catatan pertama di halaman itu**, mulai sejajar, dan diratakan ke tinggi terkecil yang muat. `w15:footnoteColumns` di `sectPr` menggantikan jumlah kolomnya, dengan jarak 36 pt. Garis pemisah hanya di atas kolom pertama. Catatan yang seluruhnya pindah ke halaman tanpa isi berdiri dalam satu kolom; sisa catatan yang terbelah tetap memakai kolom semula. | PDF Word (`word-footnotes-in-columns`, N5–N11, NP2, NT3b, NT4b) | U |
| FN-07 | Sisa catatan melewati akhir bagian, atau paragraf berikutnya `pageBreakBefore` | Sisa catatan mendapat halaman sendiri dulu, juga di depan bagian `continuous`. Halaman itu sudah milik bagian **berikutnya**: kepala dan kaki halamannya, dan nomor awalnya (`pgNumType start`) diulang di tiap halaman itu. Pemisah halaman di dalam teks dianggap sudah selesai bila halaman berakhir karena catatan. | PDF Word (NT2a–c, NT9a–b, NT10b, NT21) | U |
| FN-08 | Pemisah bagian `continuous` pada halaman yang memuat catatan kaki | Bagian baru tetap di halaman yang sama bila semua catatannya muat. Standar menyatakan sebaliknya; Word sekarang tidak mengikutinya. | PDF Word (FN4); P1 §17.18.77 | U |
| FN-09 | `footnotePr/pos` | Hanya yang di **`sectPr`** yang berlaku; setelan tingkat dokumen diabaikan. `beneathText`: catatan langsung di bawah teks, dan bila bersambung, di bawah teks halaman berikut. `sectEnd` untuk catatan kaki diperlakukan sebagai `beneathText`. | PDF Word (NT20a–d); OI §2.1.307, §2.1.534 | U, M |
| FN-10 | Format nomor tidak ditulis | Catatan kaki desimal, catatan akhir `lowerRoman`. | OI §2.1.304 | M |
| FN-11 | `numRestart` | `eachSect` dan `eachPage` memulai lagi dari `numStart`. `eachPage` bergantung pada paginasi, jadi tata letak diulang sampai nomornya tetap. Tanpa itu, nomor adalah urutan di seluruh dokumen ditambah `numStart` − 1 milik bagiannya. Catatan bertanda sendiri (`customMarkFollows`) tidak dihitung. | PDF Word (NT14–NT20) | U |
| FN-12 | Format, awal, dan pengulangan nomor di `settings.xml` | Diabaikan; Word hanya membaca yang di `sectPr`. | PDF Word (docxide `case74`, `case75`) | U |
| FN-13 | Rujukan di sel gabungan vertikal | Catatannya di halaman tempat baris rujukan itu berada; bila tidak ada ruang di samping baris itu, baris itu pindah bersama catatannya. | PDF Word (NT12) | U |
| FN-14 | Catatan yang berakhir dengan tabel | Ada satu paragraf kosong di bawah tabel, walau berkasnya tidak memuatnya. | PDF Word (NP1, FN11–FN12) | U |
| FN-15 | `beforeAutospacing`/`afterAutospacing` pada paragraf pertama dan terakhir catatan | Tetap 14 pt di kedua ujung, tidak seperti di sel tabel. | PDF Word (NT13c) | U |
| FN-16 | Catatan kaki di bagian dengan LH-12 | Barisnya ikut kisi bagian itu; garis pemisahnya tidak. | PDF Word (`word-grid`, `word-grid3`) | U |
| FN-17 | Rujukan di tabel atau bingkai yang dililit teks | Catatannya di dasar halaman tempat tabel atau bingkai itu berada. | PDF Word (`word-stops-floats`: FT3, FR5a) | U |
| EN-01 | Letak catatan akhir | Hanya `endnotePr/pos` di **`settings.xml`** yang berlaku; yang di `sectPr` diabaikan. `sectEnd`: di akhir bagiannya, dan `noEndnote` meneruskannya ke bagian berikut. | PDF Word (NE2, NE6) | U |
| EN-02 | Catatan akhir di bagian multi-kolom | Seperti bagian `continuous` tersendiri dengan kolom yang sama: teks di atasnya diratakan, lalu catatannya diratakan sendiri, juga di halaman terakhir dokumen. | PDF Word (NE1, NE4a–c) | U |
| EN-03 | Garis di atas catatan akhir di dasar halaman | Pindah bersama baris pertama catatannya. | PDF Word (SC5) | U |
| EN-04 | Catatan akhir yang bersambung ke halaman berikut | Garis lanjutan di puncak kolom pertama tiap halaman. Halaman diisi seolah garis itu tidak ada, jadi baris terakhirnya bisa turun melewati margin bawah. | PDF Word (CE2–CE5, EN1–EN3) | U |
| EN-05 | EN-02 pada halaman tempat catatan akhir mulai | Garis pemisah hanya di kolom pertama, tetapi kolom lain mulai sejajar dengan catatan pertama. | PDF Word (NE1, NE4b–c) | U |

## A.7 Bagian, kolom, kepala dan kaki halaman

| ID | Masukan | Hasil yang diharapkan | Sumber | Status |
|---|---|---|---|---|
| SC-01 | `w:type` tidak ada | `nextPage`. | P1 §17.6.22 | S |
| SC-02 | Dua kolom diikuti bagian `continuous` | Kolom bagian sebelumnya diratakan ke tinggi terkecil yang muat. `noColumnBalance` mematikannya. | P4 §14.7.3.27; DL W1–W9 | S, D |
| SC-03 | SC-02 dengan pemisah kolom eksplisit di dalamnya | Tidak diratakan di halaman yang memuat pemisah itu; halaman sesudahnya diratakan lagi. | DL S1–S7, C1–C2 | D |
| SC-04 | Bagian dua kolom sepanjang 2,5 halaman, lalu `continuous` | Hanya halaman terakhir yang diratakan. | DX | D |
| SC-05 | `type=nextColumn` | Lanjut ke kolom berikut hanya bila jumlah kolom sama dan masih ada kolom tersisa; selain itu ke halaman baru. Di halaman bersama itu letak dan lebar kolom tetap milik bagian lama; kolom bagian baru berlaku mulai halaman berikutnya. `before` paragraf pertamanya berlaku seperti di awal bagian (SP-09), dan `pgNumType start`-nya tidak dipakai. LibreOffice memperlakukannya sebagai halaman baru untuk semua dokumen mode ≥15. | DL Q5a–d, N1–N6, CS1, SC1; LO | D |
| SC-06 | `type=oddPage` atau `evenPage` yang jatuh di sisi salah, atau penomoran yang diulang | Satu halaman kosong disisipkan: ikut dihitung, tanpa kepala dan kaki halaman. Penomoran yang diulang (`pgNumType start`) hanya memicunya bila dokumen memakai `evenAndOddHeaders` atau `mirrorMargins`; dua halaman berurutan lalu tidak pernah di sisi yang sama. | PDF Word; P1 §17.18.77; DL H3 | U, S |
| SC-07 | `cols num=3`, `equalWidth` tidak ada | Tiga kolom sama lebar; rentang 1–45. `equalWidth=0` harus disertai `w:col` sebanyak `num`. | P1 §17.6.4; OI §2.1.211 | S, M |
| SC-08 | Bagian `continuous` dengan orientasi atau ukuran kertas lain | Mulai di halaman baru. | LO | D |
| SC-09 | Paragraf kosong yang hanya memuat `sectPr` | Tingginya nol, kecuali ia satu-satunya isi bagian. Setelah tabel di mode 15 barisnya tetap ada. | DX; DL S1–S7, H8 | D |
| SC-10 | Bagian `continuous`: paragraf teks terakhir `after=120`, paragraf kosong penutup, lalu paragraf pertama `before=240` | 18 pt: di sini `after` dan `before` dijumlahkan, dan yang mengurangi `before` hanya `after` milik paragraf penutup. Tiap kolom berakhir di bawah `after` paragraf terakhirnya; bagian baru mulai di bawah yang terendah, dan semua kolomnya mulai sejajar. `contextualSpacing` tetap berlaku antara dua paragraf bergaya sama. | DL S1–S7, W2a–b, W5; DX (`continuous-context`) | D |
| SC-11 | Pemisah kolom di akhir paragraf tanpa teks sesudahnya | Tanda paragrafnya pindah ke kolom berikut dan menempati satu baris di sana (bandingkan SP-11). | DL W1a–b, C1–C2 | D |
| SC-12 | `cols sep=1`, teks tidak sampai ke kolom terakhir | Garis hanya digambar di antara kolom yang berisi teks, setinggi kolom terpanjang. | perilaku Word yang umum diketahui, belum diukur | — |
| SC-13 | Pemisah halaman, lalu langsung akhir bagian (di paragraf yang sama atau di paragraf kosong sesudahnya; bookmark tidak membuatnya berisi), dan bagian berikutnya mulai di halaman baru | Hanya satu halaman baru, bukan halaman kosong di antaranya. Bila bagian berikutnya `continuous`, halaman itu tetap dibuat dan bagian baru berlanjut di sana. Berlaku di mode 12, 14, dan 15. | PDF Word (15 dokumen) | U |
| SC-14 | Paragraf kosong penutup bagian jatuh tepat di bawah halaman yang penuh, dan bagian berikutnya mulai di halaman baru | Tidak perlu tempat: tetap di halaman itu. | PDF Word (19eb128df9, 167 halaman) | U |
| HD-01 | Bagian 2 tidak punya `headerReference` jenis tertentu | Mewarisi dari bagian sebelumnya untuk jenis yang sama. Pada bagian pertama: kosong. | P1 §17.10; OI §2.1.292–297 | S, M |
| HD-02 | `titlePg` menyala, tanpa header `first` | Bagian pertama dokumen: kepala kosong. Bagian lain: memakai header `first` milik bagian sebelumnya (standar menulis kosong). | P1 §17.10.6; OI §2.1.297 | S, M |
| HD-03 | `evenAndOddHeaders` tidak ada, header `even` tersedia | Header `even` tidak dipakai. | P1 §17.10.1 | S |
| HD-03b | Halaman pertama bagian dengan `pgNumType start=2` dan `evenAndOddHeaders` | Memakai header `even`: Word menentukan ganjil/genap dari nomor awal bagian, bukan urutan halaman. | OI §2.1.292(a) | M |
| HD-04 | Header lebih tinggi dari margin atas, atau footer lebih tinggi dari margin bawah | Isi halaman terdorong ke bawah, atau berakhir lebih atas. Margin negatif berarti mutlak: isi tidak terdorong. Teks juga menghindari objek mengambang yang tertambat di header dan footer, di tempat objek itu digambar. | P1 §17.6.11 | S |
| HD-05 | `pgNumType start=1` pada bagian `continuous` di tengah halaman | Halaman itu memakai nomor lama; tetapi terhitung sebagai halaman pertama hitungan baru: halaman berikutnya bernomor `start` + 1. Bila tidak ada isi bagian itu yang muat di halaman tersebut, halaman berikutnya bernomor `start`. | DL PG2, SC2 | D |
| HD-06 | `pgNumType` tanpa `fmt` | Desimal. `chapSep` bawaan tanda hubung. | P1 §17.6.12 | S |
| HD-07 | `lnNumType start=3` | Nilai berarti jumlah baris yang dilewati, bukan nomor awal. | OI §2.1.213 | M |
| HD-08 | Bingkai (`framePr`) atau tabel mengambang di header atau footer | Tidak menambah tinggi header atau footer; teks di sampingnya yang mengalah. Kecuali bingkai dengan `yAlign="inline"`, yang ditata seperti paragraf biasa. Tabel sesudah bingkai yang menempel pada teks header turun ke bawah bingkai yang paling rendah. | PDF Word (12 dokumen nyata) | U |
| HD-09 | `gutterAtTop` | Ruang jilid ditambahkan di atas teks, bukan di kiri. Jarak header dari tepi tidak berubah. Diabaikan bila `mirrorMargins` menyala. | DL SC3, ST3; P1 §17.15.1.49 | D, S |
| HD-10 | `pgNumType chapStyle=1` | Nomor halaman didahului nomor bab dan `chapSep`: `2-1`. Babnya judul terakhir dengan gaya bawaan `heading` pada tingkat itu yang nomornya datang dari gayanya sendiri. Judul tanpa nomor, judul dengan `numPr` dari daftar lain, dan gaya turunan `Heading 1` tidak dihitung. Yang dipakai hanya nomornya, tanpa kata dan tanda di sekitarnya: `Chapter 1` menjadi `1`, `(a)` menjadi `a`. Bila nomornya tidak ada, hanya nomor halaman yang tampil. Teks di atas judul masih memakai bab sebelumnya, sedangkan header memakai bab yang mulai di halaman itu. Bab berlanjut ke bagian berikutnya. Belum terukur: header di halaman tempat dua bab mulai (Write memakai yang pertama). | DL C1–C15 (`word-page-number-formats`, `word-page-number-formats2`) | D |
| HD-11 | `pgNumType fmt="cardinalText"` atau `"ordinalText"` | Huruf kecil semua: `four`, `fourth`. Di daftar bernomor huruf pertamanya kapital. | DL uji P | D |
| HD-12 | Objek mengambang (`wrapSquare`, `wrapTight`, `wrapTopAndBottom`) di header atau footer | Mode 15: teks header itu sendiri juga mengalah. Di samping gambar selebar halaman, barisnya turun ke bawah gambar, dan isi halaman turun ke bawah baris itu ditambah `after`-nya. Bila teks footer berada di balik gambar yang menempel ke halaman, footer itu bertambah tinggi ke atas; apa yang Word lakukan sesudahnya belum diukur. Juga belum diukur: teks yang tidak punya tempat di samping maupun di bawah gambar tetap di tempatnya, dan isi halaman tidak menghindari gambar yang menutup seluruh tempatnya. Mode <15: teks header tetap di tempatnya, tertimpa gambar. | PDF Word (enam dokumen mode 15; ba2cfffd73, e80d7d2b35, a5c5107d45, 1d5505e889 mode lama) | U |
| HD-13 | `w:rtlGutter` pada section | Ruang jilid di samping margin kanan halaman pertama, untuk section itu saja; tidak berlaku bila `gutterAtTop`. Dengan `mirrorMargins`, sisinya berganti di halaman genap bersama marginnya. | ISO 29500-1 §17.6.16, §17.15.1.57; belum dibandingkan dengan Word | U |

Garis tepi halaman diukur di Word oleh proyek docx4j (CR-101, 79 berkas uji); berkasnya dipakai lagi di uji kami.

| ID | Masukan | Hasil yang diharapkan | Sumber | Status |
|---|---|---|---|---|
| PB-01 | `pgBorders`, `offsetFrom` `text` (bawaan) atau `page` | Dari teks: tepi dalam garis berjarak `space` dari teks. Dari kertas: tepi luarnya berjarak `space` dari tepi kertas. Sisi yang tidak punya garis di sebelahnya berlanjut sampai batas teks, atau sampai tepi kertas. | D4 wpb01–05, wpb10, wpd53–56 | D |
| PB-02 | `offsetFrom=text`, halaman punya header atau footer | Garis atas dan bawah diukur dari jarak header dan footer, bukan dari margin, kecuali `bordersDoNotSurroundHeader` atau `…Footer` menyala; masing-masing hanya berlaku untuk sisinya. Halaman pertama tanpa header sendiri tidak mengelilingi apa pun. | D4 wpb08–09, wpd44–47, wpd61 | D |
| PB-03 | `display=firstPage` atau `notFirstPage`; `zOrder` | Hanya halaman pertama bagian, atau semua kecuali itu. Garis digambar di atas teks, kecuali `zOrder=back`. | D4 wpb06–07, wpb12 | D |
| PB-04 | Dua bagian berbagi halaman | Seluruh halaman memakai garis dan margin bagian yang membuka halaman itu. Bagian yang mulai di tengahnya menganggap halaman itu halaman pertamanya, jadi `firstPage`-nya tidak pernah tampak. | D4 wpc01–09 | D |

## A.8 Tabel

Tabel perlu perhatian paling besar (lihat B.4). Algoritma lebar kolom Word tidak pernah didokumentasikan penuh; bagian ini merangkum yang sudah diamati.

| ID | Masukan | Hasil yang diharapkan | Sumber | Status |
|---|---|---|---|---|
| TL-01 | `tblLayout` tidak ada | `autofit`. | P1 §17.4.52 | S |
| TL-02 | `tblLayout=fixed` | Lebar kolom diambil dari `tcW`, bukan `tblGrid`, dan teks tidak pernah melebarkannya. | P1 §17.18.87; DX; DL TW2–TW10 | S, D |
| TL-03 | Autofit, semua sel punya `tcW` | Mulai dari `tcW` terbesar per kolom, lalu kolom dilebarkan sampai kata terpanjangnya muat. Kolom lain menyusut ke arah kata terpanjang masing-masing. | DL TW1–TW10, L1–L8; DX | D |
| TL-04 | Autofit, tanpa `tcW` | Kolom selebar baris terpanjang isinya. Bila total melebihi ruang, tiap kolom menyusut sebanding dengan selisih antara lebar itu dan kata terpanjangnya. | DL A1–D1, U1 | D |
| TL-05 | Kata terpanjang semua kolom pun tidak muat | Tanpa lebar tabel atau 100%: ruang dibagi sebanding dengan kata terpanjang, lalu kata dipotong. Lebar tabel dalam twip: tabel tetap melebar melewati margin. | DL LW1, SP15a, TW11–TW15 | D |
| TL-06 | Sel gabungan kolom berisi satu kata panjang | Dibagi sebanding dengan (kata terpanjang + baris terpanjang) tiap kolom. Contoh: kolom "one" dan "two words" mendapat 0,366 dan 0,634. | DL SP17, U1e, TW16–TW18 | D |
| TL-07 | `tcW w=0` atau `type=nil` | Dianggap `auto`. | OI §2.1.164, §2.1.169 | M |
| TL-08 | `type=pct` | `5000` dan `"100%"` sama-sama 100%. | OI §2.1.183 | M |
| TL-09 | `tblInd=0`, padding sel 5,4 pt | Mode 15: **garis tepi** tabel di margin. Mode ≤14: **teks sel** di margin, jadi tabel menonjol 5,4 pt ke kiri. Tabel bersarang selalu seperti mode 15. | LO (tdf#106742); DX; DL CM4 | D |
| TL-10 | `tblW=100%` pada mode ≤14 | Lebar = kolom teks + margin sel kiri dan kanan. | DX; DL CN12 | D |
| TL-11 | Padding sel tidak ditulis | 5,4 pt kiri dan kanan berasal dari gaya `TableNormal` di berkas. Bila gaya itu tidak ada: 0,5 pt, dan ini terukur. Jadi anak elemen `TableNormal` tidak diabaikan seperti kata ST-18, setidaknya untuk padding. | DX; PDF Word; OI §2.1.240 | U |
| TL-12 | Sel satu baris dengan padding atas berbeda | Teks semua sel mulai di padding atas terbesar. | DX; DL MG | D |
| TL-13 | `trHeight` tanpa `hRule` | `atLeast` (standar menulis `auto`). | OI §2.1.178 | M |
| TL-14 | `hRule=exact` | Tinggi = nilai itu + padding bawah terbesar pada baris (Microsoft). Garis tepi atas berada di dalam tinggi `exact`, tetapi di luar tinggi `atLeast`. Isi yang lebih tinggi dari baris `exact` terpotong. | OI §2.1.178; DL TS15 | M, D |
| TL-15 | Baris tabel melewati batas halaman | Terbelah antarbaris teks. Mode 15: minimal 2 baris sel tertinggal, sedangkan 1 baris boleh pindah sendirian bila paragrafnya tidak memakai kontrol janda-yatim; mode ≤14: 1 baris cukup, dan `keepNext` di dalam sel tidak menghalangi pembelahan. | DX; DL P8, Q3; PDF Word | D, U |
| TL-16 | TL-15, paragraf sel punya `after` | Paragraf dianggap selesai di halaman itu hanya bila `after`-nya ikut muat; bila tidak, baris terakhirnya pindah (bersama satu baris lagi dengan kontrol janda-yatim). | DL T2; DX; PDF Word (`anchor_meadow_health_centre_letter`) | D, U |
| TL-17 | `cantSplit` pada baris yang lebih tinggi dari halaman | Mulai di halaman baru, lalu **tetap terbelah** antarbaris teks. Catatan Microsoft menulis kelebihannya terpotong; PDF Word tidak menunjukkannya. | PDF Word; OI §2.1.118 | U |
| TL-18 | `tblHeader` pada baris pertama | Diulang di tiap halaman dan tiap kolom. Baris kepala tidak pernah tinggal sendirian di dasar halaman; yang lebih tinggi dari halaman terbelah dan tidak diulang. Write sudah berhenti mengulang mulai 70% tinggi halaman (perkiraan, belum diukur). | P1 §17.4.49; DL H1–H8, HR1, RW20 | S, D |
| TL-19 | `keepNext` di baris tabel | Yang dilihat hanya paragraf pertama sel pertama. | DL KR1–KR2 | D |
| TL-20 | Dua tabel berurutan bergaya sama tanpa paragraf di antaranya | Digabung menjadi satu, kecuali salah satunya mengambang (`tblpPr`). | OI §2.1.147 | M |
| TL-21 | Dua sel bersebelahan berbeda garis tepi | (1) `nil`/`none` kalah. (2) Bobot = lebar (1/8 pt) × nomor jenis; titik dan putus-putus berbobot 1. (3) Bobot sama: urutan `single, thick, double, dotted, dashed, …`. (4) Jenis sama: warna lebih gelap menang. | OI §2.1.167 | M |
| TL-22 | Sumber garis tepi sel | Sel → gaya tabel → `tblPrEx` → `tblBorders`. `tblPrEx` berlaku untuk satu baris saja, dan bisa mengganti garis tepi maupun padding selnya. | OI §2.1.167; PDF Word | M, U |
| TL-23 | `tblCellSpacing=s` di tabel atau di barisnya | Jarak antarsel 2s, begitu pula antara sel tepi dan bingkai tabel. Setiap sel punya keempat garisnya sendiri dan bingkai digambar di sekeliling tabel; tidak ada konflik garis tepi. Tinggi satu baris = isi + padding + dua garis sel + 2s. Garis samping bingkai berpusat di tepi kisi; garis atas dan bawahnya mengambil tempat. | OI §2.1.167; DX; PDF Word (7, 15, dan 50 twip) | M, U |
| TL-24 | Tabel bersarang yang melewati halaman | Terbelah antarbaris tabel dalam, lalu antarbaris teksnya. Baris yang terikat sel gabungan vertikal pindah bersama. | DL U4c–d, N1–N8 | D |
| TL-25 | `trHeight` `atLeast` pada baris yang terbelah | Tinggi minimal itu berlaku untuk **tiap potongan**, ditambah padding atas dan bawah sel. Bila potongan setinggi itu tidak muat di sisa halaman, seluruh baris pindah. | PDF Word | U |
| TL-26 | `noWrap` pada sel yang punya lebar dalam twip | Teks tetap dilipat pada lebar itu; `noWrap` hanya berpengaruh pada lebar otomatis. | PDF Word | U |
| TL-27 | Garis tepi tabel `double` | Menempati tiga kali `sz`-nya: garis, celah, garis. | PDF Word | U |
| TL-28 | Sel gabungan vertikal yang melewati halaman | Isinya berlanjut di halaman berikut di samping baris-baris sisanya, dan ikut menentukan tinggi baris terakhirnya. | PDF Word | U |
| TL-29 | `hideMark` pada sel | Paragraf kosong di akhir sel tidak mengambil tempat sama sekali, juga jaraknya. | PDF Word | U |
| TL-30 | Garis tepi majemuk | `thinThickSmallGap` dan `thickThinSmallGap`: garis tebal setebal `sz`, celah dan garis tipisnya selalu ¾ pt. `…MediumGap`: garis tebal `sz`, celah dan garis tipis masing-masing setengahnya. Urutannya terbalik dari namanya: `thinThick…` berarti yang tebal di atas atau di kiri. `…LargeGap` memakai angka LibreOffice (1½ pt, celah `sz`, ¾ pt), belum diukur. `thinThickThin…Gap` dianggap mengikuti angka yang sama, dengan garis tipis di kedua sisi; belum diukur. | PDF Word (046eaac0a6, b2aba6af49) | U, ? |

**Tidak diketahui:** pembulatan persis tiap langkah autofit; kata panjang di sel gabungan pada tabel yang menyempit; pembagian ruang bila margin sel saja sudah lebih lebar dari ruangnya. Rumus kecerahan warna TL-21 di sumber berupa gambar yang hilang dari salinan teks saya.

## A.9 Objek mengambang

| ID | Masukan | Hasil yang diharapkan | Sumber | Status |
|---|---|---|---|---|
| FL-01 | `wp:inline` | Berlaku seperti satu huruf besar: menaikkan tinggi baris. `distT`/`distB` diabaikan. | P1 §20.4.2.8 | S |
| FL-02 | `positionH relativeFrom=column` di bagian dua kolom | Diukur dari tepi kiri kolom tempat jangkar berada. | P1 §20.4.3.4 | S |
| FL-03 | `positionV relativeFrom=paragraph` | Diukur dari atas jarak `before` milik paragraf jangkarnya sendiri, jadi bukan dari baris pertamanya. `relativeFrom=line` diukur dari baris tempat jangkar, setelah baris itu digeser objek lain. Catatan Microsoft menyebut nilai ini tidak didukung, tetapi **398 dokumen simpanan Word dalam pul saya memakainya**. Dukung penuh. | OI §2.1.1339; DL G7–G10; PDF Word | U, D |
| FL-04 | `wrapSquare` | Kotak bungkus = `extent` + `effectExtent` + `dist*`. | P1 §20.4.2.17 | S |
| FL-05 | `wrapTight`/`wrapThrough` | Poligon dalam ruang 21600 × 21600, ditutup otomatis. | P1 §20.4.2.16 | S |
| FL-06 | Baris teks bersinggungan vertikal ≥0,5 pt dengan objek | Baris itu ikut terbungkus. | DX | D |
| FL-07 | Celah di samping objek sangat sempit | Teks tidak ditaruh di celah 17,5 pt atau kurang; baris turun ke bawah objek. | DL NR2 | D |
| FL-08 | `wrapTopAndBottom` | Tidak ada teks di kiri dan kanan. Untuk jangkar halaman atau margin, berlaku pada seluruh pita. | P1 §20.4.2.20; DX | S, D |
| FL-09 | `behindDoc=1` dengan `wrapSquare`, mode 15 | `behindDoc` diabaikan, kecuali di kepala/kaki halaman. | LO | D |
| FL-10 | Jangkar di dalam sel, `layoutInCell=0`, mode 15 | Tetap diperlakukan sebagai `layoutInCell=1`. | LO | D |
| FL-11 | `allowOverlap=0` pada dua objek yang bertumpuk | Objek kedua digeser. Arah dan jaraknya tidak lengkap terdokumentasi. | P1 §20.4.2.3; DL G, DR | S, ? |
| FL-12 | Objek `relativeFrom=page` di kepala halaman | Teks isi ikut mengalir mengelilinginya. | DL DH1 | D |
| FL-13 | Tabel mengambang (`tblpPr`) melewati halaman | Terbelah; sisanya di puncak halaman berikut dan baris kepala diulang. `doNotBreakWrappedTables` mematikannya. | DL FT5; P4 §14.7.3.10 | D, S |
| FL-14 | `wp14:sizeRelH`/`sizeRelV`, `pctPosHOffset` | Mengalahkan `extent` dan `posOffset`; nilai biasa hanya cadangan. | ODX §2.18.1 dan sekitarnya | M |
| FL-15 | `docPr id=0` | Word gagal memuat gambar. Selalu tulis id positif yang unik. | OI §2.1.1335 | M |
| FL-16 | Objek sesudah page break di tengah paragraf | Ikut ke halaman berikutnya: page break mengakhiri satu bagian paragraf, dan objek milik bagian sesudahnya. | PDF Word | U |
| FL-17 | Isi kotak teks lebih tinggi dari kotaknya | Dipotong di tepi atas dan bawah bagian dalam (kotak dikurangi inset), juga di tengah baris. Gambar sebaris dipotong di keempat tepi itu, huruf tidak dipotong di kiri dan kanan. | PDF Word | U |
| FL-18 | `spAutoFit`, atau `mso-fit-shape-to-text:t` | Tinggi kotak dihitung ulang dari isinya, menjadi lebih tinggi **atau lebih rendah**; tinggi yang tersimpan diabaikan. Berlaku juga untuk kotak sebaris dan di dalam grup. | PDF Word | U |
| FL-19 | Garis tepi kotak teks | Teks bergeser ke dalam sejauh setengah tebal garis di setiap sisi, juga bila garisnya `noFill`. | PDF Word | U |
| FL-20 | `wrap="none"`, atau `mso-wrap-style:none` | Baris hanya berakhir di akhir paragraf atau di jeda baris. Bersama `spAutoFit`, lebar kotak menjadi selebar baris terpanjang ditambah inset, dan lebar itulah yang dipakai untuk menengahkan kotaknya. | PDF Word (`vaccines_history_chapter`, `chinese_costume_design_course`) | U |
| FL-21 | Objek yang mendorong paragraf jangkarnya sendiri keluar halaman | Objek pindah ke halaman berikut bersama paragrafnya, dan teks di atasnya tetap di tempat semula, tidak terdorong. Yang didorong keluar kolom pindah ke kolom berikutnya. | PDF Word | U |
| FL-22 | Garis mendatar (`v:rect` dengan `o:hr`) | Lebarnya lebar kolom, atau bagiannya menurut `o:hrpct`. Barisnya setinggi baris teks biasa, atau setinggi garisnya bila lebih tebal. Di mode < 15 Word menaruh garis di dasar baris; Write menaruhnya di garis dasar huruf (beda sekitar 2,6 pt). | PDF Word (7 dokumen) | U |

Frekuensi dalam pul 4.176 dokumen (**U**): `wrapNone` 296 dokumen, `wrapSquare` 172, `wrapTopAndBottom` 34, `wrapTight` 28, `wrapThrough` 21, tabel mengambang 205, `framePr` 79. Kerjakan `wrapNone` dan `wrapSquare` lebih dulu.

### Isi gambar

Diukur dari PDF buatan Word dalam korpus.

| ID | Kasus | Aturan |
|---|---|---|
| GB-01 | `fillRef` dan `lnRef` | Nomornya menunjuk isian atau garis di tema, dengan `phClr` diganti warna yang disebut. Nomor 1001 ke atas menunjuk `bgFillStyleLst`. Tanpa tema, berlaku warna bawaan Word yang baru (aksen 6 = `4EA72E`). |
| GB-02 | `shade` dan `tint` | Dihitung pada cahaya linear, bukan pada nilai sRGB: `4F81BD` dengan `shade` 50% menjadi `385D8A`. |
| GB-03 | `path="circle"` | Selalu berpusat di tengah dan berjari-jari setengah diagonal, apa pun isi `fillToRect`. `path="rect"` berupa bingkai-bingkai. |
| GB-04 | `gain` dan `blacklevel` (watermark gambar) | Dengan `gain="19661f" blacklevel="22938f"`, 0 menjadi 205 dan 255 tetap 255. Abu-abu memakai bobot 0,2126/0,7152/0,0722. |
| GB-05 | Watermark teks | Tinggi em = tinggi kotak, dan lebar teks ditarik memenuhi kotak. |
| GB-06 | Nama font berisi tebal atau miring (`Arial Bold`, `Calibri,Italic`) | Dibaca sebagai keluarga fontnya, lalu ditebalkan atau dimiringkan. |
| GB-07 | JPEG yang menyimpan dua kepadatan | Nilai EXIF mengalahkan nilai JFIF. |
| GB-08 | Arsiran (`pattFill`) | Belum digambar sebagai pola. Write memakai campuran kedua warnanya menurut kerapatan pola. |

## A.10 Penomoran

| ID | Masukan | Hasil yang diharapkan | Sumber | Status |
|---|---|---|---|---|
| NU-01 | `num` tanpa `lvlOverride`; dua `num` menunjuk `abstractNum` yang sama | Berbagi satu hitungan. | P1 §17.9.15; DL LO1–LO9 | S, D |
| NU-02 | `num` kedua dengan `lvlOverride/startOverride=1` | Hitungan dimulai lagi dari 1 pada pemakaian pertama. | P1 §17.9.26 | S |
| NU-03 | `lvlOverride/lvl/start=5` | `start` di dalam `lvl` itu **diabaikan**; hanya `startOverride` yang berlaku. `lvlRestart` di tempat itu juga diabaikan. | OI §2.1.290, §2.1.280 | M |
| NU-04 | `w:start` tidak ditulis | 0 menurut standar. | P1 §17.9.25 | S |
| NU-05 | `lvlRestart` tidak ada | Level n dimulai lagi setelah level mana pun yang lebih tinggi muncul. | P1 §17.9.10 | S |
| NU-06 | `lvlRestart=0` | Tidak pernah dimulai lagi. | P1 §17.9.10; OI §2.1.280 | S, M |
| NU-07 | `lvlText="%1.%3"` pada level 2 | **Seluruh teks nomor diabaikan**, karena `%3` lebih tinggi dari level saat ini. | OI §2.1.281 | M |
| NU-08 | `lvlText` panjang | Maksimal 9 penanda dan 31 karakter setelah diisi. | OI §2.1.281 | M |
| NU-09 | `isLgl` pada level 3, level 1 berformat romawi | `1.2.3`, bukan `I.2.3`. Hanya `decimalZero` yang tetap memakai nolnya: `Section 1.01`. | P1 §17.9.4; PDF Word di korpus | S, U |
| NU-10 | `suff` tidak ada | Tab. Posisi teks mengikuti tab level atau indentasi gantung. | P1 §17.9.28 | S |
| NU-11 | `numFmt=bullet` dengan `%1` di `lvlText` | `%1` tidak diisi. | OI §2.1.284 | M |
| NU-12 | `pPr` pada level | Hanya `jc`, `ind`, dan `tabs` yang dipakai. | OI §2.1.287 | M |
| NU-13 | Judul bernomor: gaya `Heading 2` punya `numPr` dengan `numId`, level punya `pStyle=Heading2` | Level ditentukan oleh `pStyle`, bukan `ilvl` di gaya. Satu gaya hanya boleh dimiliki satu level. | P1 §17.9.23 | S |
| NU-14 | Gaya menunjuk `numId`, tetapi level itu `pStyle`-nya milik gaya lain | Paragraf mendapat indentasi tanpa nomor. Tidak berlaku untuk gaya yang **diturunkan** dari pemilik level itu: PDF Word di korpus (`word-page-number-formats2`) mencetak `Chapter 2` di depannya, dan Write juga. Gaya yang menulis `numPr` sendiri belum terbukti; Write memberinya nomor. | DX; PDF Word di korpus | D |
| NU-15 | Format huruf nomor | Mengikuti format tanda paragraf, lalu ditimpa `rPr` level. | DX; DL LF1–LF6 | D |
| NU-16 | `numId=0` langsung di paragraf | Penomoran dari gaya dimatikan. | P1 §17.9.18 | S |
| NU-17 | Format nomor lain (`numFmt`), termasuk kata, huruf Asia, dan nilai besar | Hitungannya mulai lagi dari awal setelah 32767. Huruf (`lowerLetter` dan sejenisnya) diulang paling banyak 30 kali, lalu mulai lagi dari satu huruf. Nilai cetakan Word disimpan sebagai uji di `crates/write-doc/tests/number-formats.tsv`. | DL uji L (`word-page-number-formats`) | D |
| NU-18 | Paragraf kosong yang hanya menutup bagian (`sectPr`), dengan gaya bernomor | Tidak mendapat nomor dan tidak ikut dihitung. | tiga dokumen korpus, dari daftar isi yang disimpan Word (`cargo run --release -p write-doc --example headings`) | U |
| NU-19 | `lvlJc="right"` (bawaan daftar i. ii. iii.) atau `"center"` | Nomornya **berakhir**, atau bertitik tengah, di tempat ia biasanya mulai (`left` − `hanging`). Teks sesudahnya mulai di tab berikutnya dari sana, jadi tetap di indentasi walau nomornya lebih lebar daripada `hanging`. | PDF Word (14 dokumen) | U |

## A.11 Field, daftar isi, sitasi

| ID | Masukan | Hasil yang diharapkan | Sumber | Status |
|---|---|---|---|---|
| FD-01 | `fldChar begin`, `instrText`, `separate`, hasil, `end` | Tampilkan hasil yang tersimpan; jangan hitung ulang saat membuka. | P1 §17.16.18 | S |
| FD-02 | Field bersarang, misalnya `IF` memuat `PAGE` | Pasangan `begin`/`end` memakai tumpukan; instruksi terpecah di banyak run harus digabung. | P1 §17.16 | S |
| FD-03 | `fldChar begin` tanpa `end` | Jangan membuang isi. DX menampilkannya sebagai teks biasa. | DX | D |
| FD-04 | `w:dirty=1` atau `updateFields` | Word menawarkan pembaruan saat membuka. Dalam pul saya: `dirty` 0 dokumen, `updateFields` 1. | P1 §17.16.18; DL NP, ST1 | S, D, U |
| FD-05 | `fldLock=1` | Tidak pernah diperbarui. | P1 §17.16.18 | S |
| FD-06 | `PAGE`, `NUMPAGES` di isi, kepala, atau kaki halaman | Selalu dihitung saat tata letak, jangan percaya cache. | DL PF1–PF8 | D |
| FD-07 | `TOC \o "1-3" \h \z \u` | Entri dari Heading 1–3 dan paragraf ber-`outlineLvl`. Microsoft: `\o` mencakup gaya mana pun dengan level kerangka yang cocok. | P1 §17.16.5.68; OI §2.1.502 | S, M |
| FD-08 | Nomor halaman di entri TOC | Nomor yang **ditampilkan** halaman itu (`pgNumType`), bukan urutan fisik. Pada data saya, 94,2% entri cocok setelah satu selisih tetap per dokumen dihitung. | diukur di B.2 | U |
| FD-09 | `SEQ Gambar \* ARABIC`, `\r 5`, `\c`, `\s 1` | Berikutnya; mulai lagi dari 5; ulangi nomor sebelumnya; mulai lagi setelah setiap Heading 1. Huruf besar-kecil nama tidak dibedakan. | P1 §17.16.5.56; DL Q1–Q14 | S, D |
| FD-10 | `PAGEREF x \p` | "above" atau "below" bila sehalaman, selain itu "on page N". | DL FD2, PF1–PF3 | D |
| FD-11 | `REF x \r`, `\n`, `\w` | Nomor paragraf dalam konteks relatif, tanpa konteks, dan penuh. | P1 §17.16.5.51; OI §2.1.488 | S, M |
| FD-12 | Paragraf biasa yang **dimulai** dengan gaya karakter milik sebuah judul (`Heading 2 Char`) | Bagian itu saja yang masuk daftar isi, pada tingkat judulnya, tanpa nomor. Bagian yang sama di tengah kalimat tidak ikut. | dua dokumen simpanan Word di korpus | U |
| FD-13 | `TOC \f \u` tanpa `\o` | Hanya entri dari field `TC`. Paragraf yang punya tingkat garis besar (`\u`) tidak ikut, walaupun switch-nya ada. | satu dokumen simpanan Word di kumpulan setelan | U |
| FD-14 | `STYLEREF` ke teks yang berakhir dengan spasi | Spasi di ujungnya dibuang. | satu dokumen simpanan Word di kumpulan setelan | U |
| CT-01 | Sumber sitasi | Part `customXml/itemN.xml` dengan namespace `…/officeDocument/2006/bibliography`, akar `b:Sources` (atribut `SelectedStyle`, `StyleName`), tiap `b:Source` punya `b:Tag`. | P1 §22.6 | S |
| CT-02 | `CITATION Tag \p 12 \n \y \t \f "lihat " \s ", dst." \m Tag2` | `\p` halaman, `\v` jilid, `\f` awalan, `\s` akhiran, `\n` tanpa nama, `\y` tanpa tahun, `\t` tanpa judul, `\m` sumber tambahan. Biasanya dibungkus SDT `w:citation`. | P1 §17.16.5.8; OI §2.1.458 | S, M |
| CT-03 | `BIBLIOGRAPHY` | Hasilnya disimpan sebagai paragraf biasa di dalam field. Pertahankan hasil lama bila gaya sitasinya tidak dikenal. | P1 §17.16.5.7; OI §2.1.457 | S, M |

Part bibliografi muncul di 798 dari 4.176 dokumen (**U**), sering kali kosong. Kehilangan part ini saat menyimpan adalah kerusakan, walau tidak terlihat di halaman.

## A.12 Perubahan terlacak dan komentar

| ID | Masukan | Hasil yang diharapkan | Sumber | Status |
|---|---|---|---|---|
| TR-01 | `w:ins`, `w:del`, `w:moveFrom`, `w:moveTo` | Word tidak mendukung `ins` di dalam `ins`, `del` di dalam `del`, atau `moveFrom` di dalam `moveFrom`. `w:author` wajib ada. | OI §2.1.336 dan catatan `ins`/`del` di sekitarnya | M |
| TR-02 | Teks di `w:del` | Memakai `w:delText`. Tampilan "All Markup" dengan balon: teks terhapus tidak memakan ruang baris. | P1 §17.13.5; DL MK1 | S, D |
| TR-03 | Tanda paragraf terhapus (`rPr/del`) | Paragraf menyatu dengan berikutnya dalam tata letak. | P1 §17.13.5.15; DL MK3, MK7 | S, D |
| TR-04 | Baris tabel terhapus (`trPr/del`) | Tidak memakan tinggi, tetapi isinya masih ikut menentukan lebar kolom autofit. | DL MK6, MK11h–j | D |
| TR-05 | PDF dengan balon | Halaman diperkecil (0,7422 pada uji DL). Jangan pakai PDF seperti itu sebagai acuan posisi. | DL TR1–TR11 | D |
| CM-01 | `comments.xml` + `commentsExtended.xml` | `w15:paraId` menunjuk **paragraf terakhir** komentar; `paraIdParent` membentuk balasan; `done` berarti selesai. | DOCX §2.1.2, §2.5.3 | M |
| CM-02 | `w14:paraId` | Heksadesimal, lebih dari 0 dan kurang dari 0x80000000, unik per part (boleh berulang antar `Choice`/`Fallback`). | DOCX §2.6.2.3 | M |
| CM-03 | `commentsIds.xml` (`w16cid`), `commentsExtensible.xml` (`w16cex`) | Memetakan `paraId` ke `durableId`; tanggal UTC di part terakhir. Keduanya harus selamat saat menyimpan. | DOCX (edisi baru, dibaca lewat ringkasan) | M |

## A.13 Kontrol konten, persamaan, gambar

| ID | Masukan | Hasil yang diharapkan | Sumber | Status |
|---|---|---|---|---|
| SD-01 | `w:sdt` tingkat blok, run, baris, atau sel | Isi `sdtContent` ditata seolah pembungkusnya tidak ada. | P1 §17.5.2 | S |
| SD-02 | `w:dataBinding` ke customXml yang isinya berbeda | Nilai dari customXml menggantikan isi saat dibuka. Diabaikan untuk rich text. | P1 §17.5.2.6 | S |
| SD-03 | `showingPlcHdr` | Isi adalah teks petunjuk, bukan data pengguna. | P1 §17.5.2.39 | S |
| MA-01 | `m:oMath` di tengah teks, `m:oMathPara` sendirian | Gaya sebaris dan gaya tampilan; tinggi dari tabel MATH milik Cambria Math. | P1 §22.1; DL EQ1–EQ28 | S, D |
| MA-02 | Persamaan dalam perubahan terlacak | `moveFrom`/`moveTo` di dalam persamaan dibaca sebagai hapus dan sisip. | OI §2.1.336 | M |
| DR-01 | `mc:AlternateContent` berisi DrawingML (`wps`) dan `v:` | Pakai `Choice` pertama yang seluruh awalan `Requires`-nya dikenal; kalau tidak ada, `Fallback`. Yang tidak dipilih tidak boleh memicu galat. | P3 §10.2 | S |
| DR-02 | DR-01 saat menyimpan | Word menulis satu `Choice` plus `Fallback` VML di dalam `w:r`. Bila bentuk diubah, `Fallback` harus dibuat ulang atau dibuang, jangan dibiarkan basi. | ODX §2.2.7 | M |
| DR-03 | `v:shape` dalam `w:pict` | Tetap harus dirender: masih dipakai untuk tanda air dan berkas lama. | P4 §14; DL VM1–VM30 | S, D |
| DR-04 | Kotak teks `wps:txbx` | Isi dipotong pada tinggi kotak, kecuali `spAutoFit`. | DL OB1 | D |

## A.14 Atribut dan elemen yang tidak dikenal

| ID | Masukan | Hasil yang diharapkan | Sumber | Status |
|---|---|---|---|---|
| UK-01 | Namespace asing yang terdaftar di `mc:Ignorable` | Diabaikan tanpa galat. | P3 §10 | S |
| UK-02 | UK-01 lalu disimpan ulang | Standar tidak mewajibkan elemen itu dipertahankan. Untuk aplikasi ini sebaiknya **dipertahankan**, supaya fitur Word yang belum didukung tidak hilang diam-diam. | keputusan rancangan | — |
| UK-03 | `w:rsid*` | Boleh dibuang. Jumlahnya besar dan tidak memengaruhi tampilan. | P1 §17.15.1.70 | S |

## A.15 Perbedaan menurut `compatibilityMode`

Nilai ada di `settings.xml` → `w:compat/w:compatSetting[@w:name="compatibilityMode"]`: 11 = Word 2003, 12 = 2007, 14 = 2010, 15 = 2013 ke atas. **Bila tidak ada, artinya 12** (DOCX, [compatibilityMode](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/90138c4d-eb18-4edc-aa6c-dfb799cb1d0d)).

Sebaran pada 6.108 berkas ber-`Microsoft Office Word` (**U**): 15 = 3.208; 14 = 1.297; tanpa nilai = 894; 12 = 629; 11 = 80. Artinya sekitar 47% berkas itu bukan mode 15. Korpusnya condong ke berkas uji lama, jadi porsi pada dokumen pengguna masa kini kemungkinan lebih kecil.

| Perilaku | Mode ≤14 | Mode 15 | Aturan |
|---|---|---|---|
| Penyusutan spasi pada perataan kiri-kanan | Tidak | Sampai 75% | JU-01, JU-02 |
| `before` pada `pageBreakBefore` | Dipertahankan sebagian | Dibuang | SP-07, SP-08 |
| Paragraf yang hanya berisi pemisah halaman, di bawah halaman yang penuh | Tetap di sana | Pindah, jadi ada halaman kosong | PG-16 |
| Teks header di samping gambar header | Tertimpa | Mengalah | HD-12 |
| Titik nol `tblInd` tabel utama | Teks sel | Garis tepi | TL-09 |
| Lebar tabel persen | Kolom + margin sel | Kolom | TL-10 |
| Pembelahan baris tabel | 1 baris cukup | 2 baris tiap sisi | TL-15 |
| Tab melewati margin | Keluar margin | Dijepit atau turun | TB-04, TB-05 |
| `layoutInCell=0` di tabel | Dihormati | Diabaikan | FL-10 |
| `behindDoc` pada objek terbungkus | Dihormati | Diabaikan | FL-09 |
| Pemisahan teks Asia Timur (mode 12) | Hanya di spasi | Antar-ideograf (sejak 14) | LB-09 |
| Ligatur | Tidak, kecuali `enableOpenTypeFeatures` | Ya, bila diminta | DX |

Ada kabar baik dari DL: dari 64 setelan `w:compat` lama, pada mode 15 hanya **dua** yang mengubah baris: `suppressTopSpacing` dan `useFELayout`. Jadi untuk dokumen mode 15, setelan lain cukup disimpan apa adanya (status D; diuji di Word 16 Mac, CP1–CP20).

## A.16 Aturan yang bertentangan antarsumber

Empat hal ini jangan dikunci sebagai uji sebelum ada bukti dari Word:

1. **LH-05**: metrik hhea atau win untuk font yang keduanya berbeda.
2. **PG-11**: kontrol janda-yatim dan `keepLines` di dalam tabel.
3. **HY-02**: zona pemenggalan.
4. **FL-03**: catatan Microsoft lawan berkas nyata. Untuk yang ini berkas nyata cukup kuat, jadi ikuti berkas.

TL-11 lawan ST-18 sudah terjawab dari PDF Word: padding sel di `TableNormal` milik berkas dipakai. FN-08 juga: bagian `continuous` tetap di halaman yang sama bila semua catatan muat.

## A.17 Perubahan Word yang akan datang

Microsoft mengumumkan (MC1551147) bahwa Word akan **menghentikan setelan kompatibilitas lama untuk dokumen dalam Compatibility Mode mulai Desember 2026** di Windows, dan sekitar Mei 2027 di Mac (sumber tidak sepakat soal tanggal Mac). Tata letak dokumen lama bisa bergeser. Saya tidak menemukan daftar setelan yang terkena.

Akibatnya bagi proyek ini:

- Aturan kolom "Mode ≤14" di A.15 menggambarkan Word **sebelum** perubahan itu.
- Setiap PDF acuan harus dicatat versi Word dan tanggal pembuatannya.
- Prioritaskan mode 15. Mode lama cukup setara perilaku sebelum perubahan sampai ada bukti baru.

Sumber: [mc.merill.net](https://mc.merill.net/message/MC1551147), [windowsreport.com](https://windowsreport.com/microsoft-word-changes-could-break-formatting-in-older-documents-starting-december-2026/), [office-watch.com](https://office-watch.com/2026/word-compatibility-mode-change/).

## A.18 Sepuluh aturan yang paling mungkin merusak kecocokan halaman

Urutan ini penilaian saya, berdasarkan data B.4 dan seberapa sering fiturnya muncul.

1. **Identitas dan metrik font** (LH-01 sampai LH-05, B.6). Salah font berarti salah semuanya; pada LibreOffice, dokumen dengan font lain cocok 56,9% lawan 89,1%.
2. **Lebar kolom tabel autofit** (TL-03 sampai TL-06).
3. **Pembelahan baris tabel dan baris kepala berulang** (TL-15 sampai TL-18, TL-24, TL-25).
4. **Penyusutan spasi pada perataan kiri-kanan mode 15** (JU-01). Satu kata per baris cukup menggeser halaman.
5. **Tinggi baris dan pembulatannya** (LH-06 sampai LH-10).
6. **Jarak paragraf di puncak halaman dan antarbagian** (SP-02, SP-06 sampai SP-09).
7. **Rantai `keepNext`, kontrol janda-yatim, dan ruang pengali yang boleh menggantung** (PG-01 sampai PG-09, PG-14, PG-15).
8. **Penempatan dan pembelahan catatan kaki** (FN-01 sampai FN-17). Penting untuk penulis dokumen panjang.
9. **Objek dan tabel mengambang** (FL-03 sampai FL-13).
10. **Penyimpangan pemisah baris dari UAX 14, tab lewat margin, dan pemenggalan** (LB-01 sampai LB-05, TB-04, HY-02).

---

# Bagian B. Mengukur kecocokan tanpa Word

Semua angka di bagian ini dihitung skrip dari berkas yang benar-benar diunduh. Rentang dalam kurung siku adalah interval kepercayaan 95% (Wilson). Klaim yang hanya saya baca, tidak saya hitung, ditandai "klaim pembuatnya".

## B.1 Tiga lapis acuan

| Lapis | Acuan | Dipakai untuk |
|---|---|---|
| 1 | PDF buatan Word yang berpasangan dengan .docx | Kebenaran utama: jumlah halaman, isi halaman, isi baris, posisi |
| 2 | Bukti yang ditinggalkan Word di dalam .docx | Memperluas jangkauan ke ribuan berkas tanpa PDF |
| 3 | LibreOffice | Pembanding, bukan kebenaran. Aplikasi yang sepakat dengan LibreOffice tetapi berbeda dengan PDF Word tetap salah |

Lapis 1 pun bukan satu kebenaran. PDF `docxide-pdf` sebagian besar lahir dari layanan ekspor daring Word, sedangkan PDF `dolanmiu/docx` dari Word 16 Mac desktop. Saya tidak menemukan korpus PDF Word **Windows** desktop yang bisa dijangkau dari sini.

## B.2 Seberapa bisa dipercaya bukti di dalam .docx

Diuji pada dokumen nyata yang punya PDF buatan Word (`docxide-pdf`, kelompok `scraped`).

| Bukti | Hasil ukur | Putusan |
|---|---|---|
| Nomor halaman entri TOC (cache `PAGEREF`) | 983 entri di 14 dokumen. Sama dengan halaman fisik judulnya hanya 12,2%, tetapi **94,2%** setelah satu selisih tetap per dokumen (halaman depan) dihitung; ±1: 95,1% | **Terbaik.** Tetap benar walau `Pages` basi. Kelemahannya: hanya ada di dokumen ber-TOC, dan sampelnya baru 14 dokumen |
| Posisi `w:lastRenderedPageBreak`, di luar tabel | 983 dari 1.080 cocok dengan awal halaman di PDF: **91,0%**; 94,1% bila `Pages` juga cocok | **Baik**, sebagai uji "paragraf ini mengawali halaman" |
| Posisi `w:lastRenderedPageBreak`, di dalam tabel | 69,9% | Lemah; jangan dicampur dengan yang di luar tabel |
| `Pages` di `docProps/app.xml` | 212 dari 239: **88,7%** [84,1–92,1]; ±1: 94,1%. Dokumen ≥2 halaman: 85,5%. Setelah saringan di bawah: 91,6% (n=226); disaring, `Pages` ≥2, dan punya lrpb: **95,1%** [90,2–97,6] (n=142) | **Sedang; baik setelah disaring.** Kesalahannya biasanya besar (4 lawan 105, 2 lawan 55) |
| Jumlah `lastRenderedPageBreak` + 1 | 75 dari 156: 48,1%; 24 dari 179 dokumen multi-halaman tidak punya satu pun | **Jangan dipakai** sebagai jumlah halaman |
| Cache `NUMPAGES` | 35 dari 76 nilai sama dengan `Pages`: 46% | **Jangan dipakai** |
| `Characters`, `Words` | Selisih ≤5% dengan hitung ulang sederhana: 61,9% dan 33,6% dokumen | Hanya untuk mendeteksi metadata basi |
| `Lines` | Tidak saya uji | Tidak diketahui |
| `mc:Fallback` | 369 dari 4.176 dokumen punya; hampir semuanya VML, hanya 24 dokumen memuat gambar | Tidak berguna sebagai bukti tampilan |
| `docProps/thumbnail` | 0 ditemukan | Tidak berguna |

**Saringan metadata basi** yang saya pakai: buang `Pages` bila jumlah `lastRenderedPageBreak` + 1 lebih dari 1,5 × `Pages` + 1, atau bila `Words` lebih dari 900 × `Pages`. Pada 833 dokumen yang dikonversi, 25 terbuang; LibreOffice cocok hanya 56% pada yang terbuang dan 80,1% pada yang tersisa. Terhadap PDF Word, `Pages` yang terbuang memang hanya benar 5 dari 13.

Sebab lain nilai basi atau berbeda:

- **Driver printer.** Suzanne Barnhill (Word MVP) menulis di forum Microsoft bahwa Word menata dokumen memakai informasi driver printer aktif ([10917236](https://learn.microsoft.com/en-us/answers/a/10917236), [10530969](https://learn.microsoft.com/en-us/answers/a/10530969); saya baca lewat ringkasan pencarian). `usePrinterMetrics` ada di 8 dokumen dalam pul saya. Besarnya efek ini tidak bisa saya ukur.
- **Font hilang** di komputer yang terakhir menyimpan. Tidak ada tanda di berkasnya.
- **Aplikasi lain** menyunting berkas tanpa memperbarui `app.xml`. Nama aplikasi bukan bukti: templat bawaan python-docx memuat "Microsoft Macintosh Word", jadi berkas buatannya tampak seperti buatan Word.

## B.3 Korpus

Diambil dengan klon jarang (hanya berkas .docx) ke folder kerja sementara, total sekitar 1,1 GB. "Unik" dihitung dari sidik SHA-256. "lrpb" = punya minimal satu `w:lastRenderedPageBreak`.

### Pasangan .docx + PDF buatan Word (acuan terbaik)

| Repositori | Lisensi | Isi | Catatan |
|---|---|---|---|
| [sverrejb/docxide-pdf](https://github.com/sverrejb/docxide-pdf) | Apache-2.0 (kode) | 1.375 pasangan, 4.417 halaman PDF: 1.096 uji kecil, 264 dokumen nyata dari web, 8 pemenggalan, 7 font | Creator "Microsoft Word", Word Mac 16.106.1 ke atas. Dokumen `scraped` **milik pembuatnya masing-masing**: unduh saat uji, jangan disalin ke repositori |
| [dolanmiu/docx](https://github.com/dolanmiu/docx) | MIT | 240 pasangan di `scripts/layout-probes`, 4.829 halaman PDF | Word 16 Mac desktop. Uji kecil buatan sendiri, tiap uji punya kode dan penjelasan. Paling aman untuk disalin |
| [jandira-tech/neurotic_docx_bench](https://github.com/jandira-tech/neurotic_docx_bench) | AGPL-3.0 (kode), data ODC-By | Klaim pembuatnya: 17.346 berkas, 2.925 .docx dengan PDF Word Mac, 3.503 hasil Compare Word | Data ada di Hugging Face, yang diblokir di sini. **Belum saya periksa** |

### Korpus .docx umum

| Repositori | Lisensi kode | .docx | Unik | "Microsoft Office Word" | lrpb | Keduanya |
|---|---|---|---|---|---|---|
| LibreOffice/core | MPL-2.0 / LGPL-3.0+ | 2.337 | 2.289 | 1.843 | 273 | 272 |
| plutext/docx4j | Apache-2.0 (berkas lisensi tidak saya buka) | 1.688 | 1.602 | 778 | 149 | 147 |
| sverrejb/docxide-pdf | Apache-2.0 | 1.378 | 1.376 | 268 | 162 | 161 |
| JSv4/Docxodus | MIT | 988 | 889 | 666 | 46 | 37 |
| OpenXmlDev/Open-Xml-PowerTools | MIT | 825 | 740 | 822 | 71 | 71 |
| dotnet/Open-XML-SDK | MIT | 500 | 452 | 496 | 105 | 105 |
| EvotecIT/OfficeIMO | MIT | 357 | 335 | 96 | 34 | 34 |
| jandira-tech/jubarte | Apache-2.0 | 356 | 350 | 81 | 25 | 22 |
| aspose-words/Aspose.Words-for-.NET | MIT | 356 | 343 | 349 | 42 | 42 |
| dolanmiu/docx | MIT | 276 | 276 | 14 | 10 | 10 |
| superdoc-dev/superdoc | AGPL-3.0 | 232 | 221 | 8 | 11 | 3 |
| apache/poi | Apache-2.0 (berkas lisensi tidak saya buka) | 191 | 187 | 142 | 33 | 33 |
| open-xml-templating/docxtemplater | MIT atau GPL-3.0 | 172 | 172 | 31 | 2 | 2 |
| jgm/pandoc | GPL-2.0+ | 151 | 150 | 3 | 5 | 0 |
| nissl-lab/npoi | Apache-2.0 | 136 | 132 | 110 | 16 | 16 |
| eigenpal/docx-editor | Apache-2.0 dengan pengecualian | 129 | 118 | 21 | 16 | 16 |
| xceedsoftware/DocX | Nonkomersial, **hindari** | 116 | 116 | 65 | 14 | 14 |
| apache/tika | Apache-2.0 | 91 | 81 | 55 | 8 | 8 |
| bokuweb/docx-rs | MIT | 73 | 73 | 40 | 3 | 3 |
| apache/openoffice | Apache-2.0 | 55 | 48 | 53 | 7 | 7 |
| 12 repositori lain | beragam | 275 | — | 167 | 59 | 53 |
| **Jumlah** | | **10.682** | **9.409** | **6.108** | **1.091** | **1.056** |

Dari semuanya, 44 berkas rusak, 8.063 punya `app.xml`, dan 298 lagi bertanda "Microsoft Macintosh Word". Jumlah kolom "Unik" dihitung lintas repositori, jadi lebih kecil daripada penjumlahan barisnya.

**Pul simpanan Word** untuk pengukuran: 4.176 dokumen unik dengan `AppVersion` 12, 14, 15, atau 16, `Pages` lebih dari 0, berisi teks, dan bukan dari templat python-docx. Yang `Pages` ≥2: 1.020. Yang juga punya lrpb: 842.

**Soal lisensi:** lisensi repositori mencakup kode. Berkas .docx di dalamnya bisa milik pihak lain, terutama lampiran laporan bug. Untuk proyek GPL-3.0 ini, cara yang aman adalah menyimpan daftar URL + SHA-256 dan mengunduhnya saat CI, lalu hanya menyalin berkas MIT/Apache yang jelas buatan proyeknya.

**Bias:** sebagian besar pul adalah berkas uji pustaka perangkat lunak, bukan skripsi atau laporan. Dokumen satu halaman sangat banyak dan menaikkan angka.

## B.4 Garis dasar LibreOffice

**Cara:** LibreOffice 24.2.7.2 tanpa layar, profil terpisah lewat `-env:UserInstallation`, tanpa jaringan, batas 150 detik per berkas. Jumlah halaman dibaca dengan `pdfinfo`. Sampel diambil acak seragam dengan `random.Random(20261223)` dari pul simpanan Word. Konversi yang gagal dihitung sebagai tidak cocok.

### Terhadap `Pages` yang tersimpan

| Sampel | n | Sama persis | ±1 halaman | Gagal |
|---|---|---|---|---|
| **A**: 100 acak dari semua simpanan Word | 100 | **91,0%** [83,8–95,2] | 94% | 1 |
| A, hanya `Pages` = 1 | 73 | 97,3% | | |
| A, `Pages` ≥ 5 | 11 | 54,5% (6 dokumen) | | |
| **B**: 100 acak dengan `Pages` ≥ 2 dan lrpb | 100 | **80,0%** [71,1–86,7] | 93% | 1 |
| **B-penuh**: semua dokumen seperti B | 842 | **78,5%** [75,6–81,1] | 92,3% | 9 |
| B-penuh, 2–4 halaman | | 86,8% | | |
| B-penuh, ≥5 halaman | | 63,4% | | |
| B-penuh setelah saringan metadata basi | 808 | 80,1% | | |
| **Seluruh pul** simpanan Word | 4.176 | **90,1%** [89,2–91,0] | 95,9% | 16 |
| Seluruh pul, 1 halaman | 3.151 | 94,7% | 98,0% | |
| Seluruh pul, 2–4 halaman | 709 | 85,3% | 96,8% | |
| Seluruh pul, ≥5 halaman | 300 | 58,3% [52,7–63,8] | 77,7% | |
| Seluruh pul, font tertutup / tidak | 2.562 / 1.598 | 93,1% / 86,2% | 97,7% / 94,1% | |

Baris menurut jumlah halaman dan font hanya menghitung dokumen yang berhasil dikonversi. Sampel 100 (91%) dan seluruh pul (90,1%) saling menguatkan. Yang dianggap "tertutup" di tabel ini adalah font yang punya pengganti di komputer uji.

Angka 90–91% terlihat baik karena sekitar tiga perempat dokumennya hanya satu halaman. **Untuk aplikasi dokumen panjang, pakai angka multi-halaman.**

### Terhadap PDF buatan Word

| Sampel | n | Sama persis | ±1 halaman |
|---|---|---|---|
| **C**: dokumen nyata dari web (`scraped`), font bawaan distro | 264 | **80,3%** [75,1–84,7] | 95,1% |
| C, 1 halaman | | 95,5% | |
| C, 2–4 halaman | | 82,4% | |
| C, 5–9 halaman | | 74,0% | |
| C, ≥10 halaman | | 60,9% | |
| C, semua font PDF Word tertutup font semetrik | 192 | 89,1% | |
| C, ada font lain | 72 | 56,9% | |
| **C dengan font semetrik penuh** (B.6) | 264 | **82,2%** [77,1–86,3] | 95,8% |
| idem, hanya dokumen yang fontnya tertutup | 192 | **90,6%** [85,7–94,0] | 98,4% |
| idem, fontnya tertutup dan ≥2 halaman | 140 | **87,1%** | |
| **Uji kecil Word Mac desktop** (`dolanmiu/docx`) | 240 | 58,8% [52,4–64,8] | 79,6% |

Baris terakhir rendah karena berkasnya memang dirancang untuk memancing perbedaan. Pakai sebagai daftar periksa per aturan, bukan sebagai ukuran umum.

Pada 239 dokumen C yang disimpan Word, LibreOffice cocok 80,8% terhadap PDF tetapi hanya 73,6% terhadap `Pages`. Jadi **metadata basi saja menurunkan skor sekitar 7 poin** walau aplikasinya benar.

### Ukuran yang lebih halus (sampel C, font semetrik)

| Ukuran | LibreOffice | Word sendiri |
|---|---|---|
| Baris dengan isi identik, gabungan semua dokumen | 88,9% | — |
| Baris dengan isi identik, dokumen median | 94,2% | — |
| Paragraf di halaman yang benar, gabungan | 72,4% | — |
| Dokumen ≥2 halaman yang jumlah halamannya sama **dan** semua paragrafnya di halaman yang benar | 110 dari 198 = 56% | — |
| Posisi lrpb di luar tabel | 61,7% | 91,0% |
| Posisi lrpb di dalam tabel | 35,4% | 69,9% |
| Entri TOC setelah selisih tetap (font bawaan distro) | 60,1% | 94,2% |

Jumlah halaman yang sama ternyata menyembunyikan banyak salah tempat: 82% cocok menurut jumlah halaman, tetapi hanya 56% dokumen multi-halaman yang benar sampai tingkat paragraf. **Jangan memakai jumlah halaman sebagai satu-satunya nilai.**

### Fitur yang menurunkan kecocokan

Dokumen C yang fontnya tertutup dan ≥2 halaman (n = 140, 122 cocok):

| Fitur | Cocok bila ada | n |
|---|---|---|
| **Tabel** | 78% (tanpa tabel: **97%**, n=67) | 73 |
| Tabel bersarang | 50% | 6 |
| Daftar isi | 67% | 9 |
| Tabel mengambang | 73% | 11 |
| Kotak teks | 73% | 15 |
| Bagian `continuous` | 75% | 20 |
| `cantSplit` | 78% | 18 |
| Gambar berjangkar | 79% | 29 |
| ≥10 halaman | 73% (kurang dari 10: 91%) | |
| Catatan kaki | 87% (tanpa: 87%) | |

Kelompok kecil di sini hanya petunjuk arah. Satu-satunya selisih yang besar dengan n memadai adalah tabel. Fitur-fitur itu juga sering muncul bersamaan, jadi angkanya bukan sebab-akibat murni.

## B.5 Skema nilai yang diusulkan

### Tingkat kecocokan per dokumen

Setiap dokumen mendapat satu tingkat tertinggi yang dicapainya. Laporkan persentase dokumen di tiap tingkat.

| Tingkat | Syarat |
|---|---|
| **K0 Aman** | Terbuka tanpa galat; simpan ulang tidak menghilangkan apa pun |
| **K1 Halaman** | Jumlah halaman sama dengan PDF Word |
| **K2 Paragraf** | K1, dan setiap paragraf mulai di halaman yang sama |
| **K3 Baris** | K2, dan setiap baris berisi teks yang sama |
| **K4 Posisi** | K3, dan garis dasar tiap baris meleset ≤0,5 pt, tepi kirinya ≤0,5 pt |

Batas 0,5 pt pada K4 adalah dua kali kisi 0,25 pt milik PDF Word (UM-01).

### Ambang

"Tahap 1" = setara LibreOffice pada korpus yang sama. "Tahap 2" = sasaran sebelum menyatakan "cocok dengan Word". Angka Tahap 1 berasal dari pengukuran di atas; **angka Tahap 2 adalah usulan saya**, dipilih di atas batas atas interval LibreOffice (kecuali N3, yang sudah hampir penuh) dan di bawah batas yang dicapai data Word sendiri. Batas N1–N6 ditulis "mendekati 100%" karena acuannya PDF Word langsung; seberapa sering dua versi Word saling cocok pada dokumen yang sama **tidak saya ukur**.

| Kode | Ukuran | Korpus | LibreOffice | Batas atas realistis | Tahap 1 | Tahap 2 |
|---|---|---|---|---|---|---|
| N1 | Jumlah halaman sama persis | C, font tertutup | 90,6% | mendekati 100% | ≥ 90% | ≥ 95% |
| N2 | N1, ≥2 halaman | C, font tertutup | 87,1% | mendekati 100% | ≥ 87% | ≥ 93% |
| N3 | Selisih ≤1 halaman | C, font tertutup | 98,4% | mendekati 100% | ≥ 98% | ≥ 99% |
| N4 | N2, dokumen bertabel | C, font tertutup | 78% | mendekati 100% | ≥ 78% | ≥ 90% |
| N5 | Semua paragraf di halaman yang benar (K2), ≥2 halaman | C | 56% | mendekati 100% | ≥ 56% | ≥ 75% |
| N6 | Baris identik, gabungan | C | 88,9% | mendekati 100% | ≥ 89% | ≥ 95% |
| N7 | Posisi lrpb di luar tabel | dokumen dengan lrpb | 61,7% | **91–94%** | ≥ 62% | ≥ 85% |
| N8 | Entri TOC setelah selisih tetap | dokumen ber-TOC | 60,1% | **94%** | ≥ 60% | ≥ 85% |
| N9 | `Pages` setelah saringan, ≥2 halaman dan punya lrpb | B-penuh | 80,1% | **sekitar 95%** | ≥ 80% | ≥ 90% |
| N10 | Uji kecil per aturan | `dolanmiu/docx`, `cases` docxide | 58,8% (hanya dolanmiu) | mendekati 100% | setiap aturan A.18 lulus | ≥ 90% |
| N11 | Simpan ulang tanpa kehilangan | semua | — | 100% | **100%** | **100%** |
| N12 | Gagal buka, macet, atau lebih dari 150 detik | semua | 16 dari 4.176 | 0 | 0 | 0 |

Aturan pemakaian:

1. **Jangan mengejar 100% pada N7, N8, dan N9.** Data Word sendiri tidak konsisten di sana. Skor di atas batas itu lebih mungkin berarti kebetulan daripada kemajuan.
2. **Bandingkan berpasangan.** Pada 192 dokumen, interval 95% lebarnya sekitar 8 poin, jadi naik-turun 2–3 poin tidak berarti. Yang bermakna adalah daftar dokumen yang berubah status. Pakai uji McNemar terhadap versi sebelumnya dan terhadap LibreOffice.
3. **Larangan mundur per dokumen.** Dokumen yang pernah K2 tidak boleh turun tanpa alasan tertulis di pull request.
4. **Laporkan terpisah** menurut font tertutup atau tidak, mode kompatibilitas, ada tabel atau tidak, dan jumlah halaman.
5. **Kunci dokumen uji** (daftar URL + SHA-256) dan sisihkan 20% yang tidak pernah dilihat pengembang, supaya aturan tidak dicocok-cocokkan ke korpus.
6. **Satu PDF bukan hukum.** Bila PDF ekspor daring dan PDF Mac desktop berbeda untuk aturan yang sama, terima keduanya.

### Isi uji simpan ulang (N11)

Buka lalu simpan tanpa perubahan, kemudian bandingkan:

- daftar part, `[Content_Types].xml`, dan semua relasi (jenis, sasaran, `TargetMode`);
- jumlah tiap nama elemen dan atribut per part, termasuk yang tidak dikenal;
- isi biner (gambar, `vbaProject.bin`, font tertanam, tanda tangan digital sebagai part);
- teks, field, bookmark, komentar, revisi, dan bibliografi secara berurutan.

Yang boleh berubah: `rsid*`, `lastRenderedPageBreak`, `proofErr`, urutan atribut, awalan namespace, dan `docProps/app.xml`. Simpan kedua kali harus menghasilkan berkas yang sama dengan simpan pertama.

Tanpa Word, "bisa dibuka Word" tidak dapat dibuktikan. Pendekatan terdekat: validasi skema dengan `OpenXmlValidator` dari Open XML SDK (MIT), ditambah batasan keras Microsoft: ST-19, FL-15, NU-08, CM-02, TR-01.

### Lapis visual (belakangan)

docxide membandingkan gambar halaman pada 150 DPI dengan tumpang tindih tinta (Jaccard) dan SSIM yang mentolerir geseran 8 piksel, lalu menggagalkan perubahan bila skor turun lebih dari 2 poin. Pola itu layak ditiru setelah K2 stabil. Sebelum itu, skor visual sulit dibaca karena satu baris yang bergeser menjatuhkan seluruh halaman.

## B.6 Font semetrik yang bebas

Lebar glyph saya ukur dari font yang tertanam di PDF buatan Word, lalu saya bandingkan dengan font bebas pada toleransi 1/1000 em.

| Font Word | Pengganti | Lisensi | Hasil ukur | Putusan |
|---|---|---|---|---|
| Calibri | Carlito 1.104 | OFL-1.1 | Regular 223/224, Bold 140/140, Italic 102/102 | Semetrik |
| **Cambria** | Caladea 1.001 (paket distro) | OFL-1.1 | Regular **47/113**, Bold **20/77** | **Tidak semetrik** |
| Cambria | Caladea CF | OFL-1.1 | 113/113 | Semetrik |
| Arial | Liberation Sans 2.1.5 | OFL-1.1 | 266 cocok; 17 beda (terutama Ibrani); 52 tidak ada (terutama Arab) | Semetrik untuk Latin, Yunani, Kiril |
| Times New Roman | Liberation Serif 2.1.5 | OFL-1.1 | 383 cocok, 3 beda | Semetrik |
| Courier New | Liberation Mono 2.1.5 | OFL-1.1 | 76/76 | Semetrik |
| **Aptos** (bawaan Word baru) | Intos atau Intos CF | OFL-1.1 | Regular 105/105 (Intos asli 103/103), Bold 67/67 | Semetrik pada glyph yang dicek |
| Aptos Display | Intos Display CF | OFL-1.1 | 56/56 | Semetrik pada glyph yang dicek |
| Georgia | Gelasio CF | OFL-1.1 | 95/95 | Semetrik |
| Segoe UI | Sindar CF (dari Selawik) | OFL-1.1 | 57/57 | Semetrik |
| Verdana | Varda CF | OFL-1.1 | 139/142 | Hampir semetrik. DejaVu Sans: 54/142, bukan pengganti |
| Tahoma | Tulkas CF | OFL-1.1 | 90/90 | Semetrik |
| Arial Narrow | Arimo Narrow CF | OFL-1.1 | 162/162 | Semetrik |
| Comic Sans MS | Comic Relief CF | OFL-1.1 | 94/94 | Semetrik |
| Arial Black | Arimo Black CF | OFL-1.1 | belum dicek | Menurut pembuatnya |
| Arial, Times New Roman, Calibri, Courier New: huruf Arab dan Ibrani | Arimo, Tinos, Celeborn, Curunir CF | OFL-1.1 | belum dicek sendiri | Semetrik menurut pembuatnya |
| Aptos | Akasia ([codeberg.org/bloudraad/akasia](https://codeberg.org/bloudraad/akasia)) | OFL-1.1 (klaim) | Situsnya diblokir | Belum diperiksa |

Font "CF" berasal dari [Compatifont](https://github.com/compatifont/compatifont) @770afe0ccbc4 (kode MIT, font OFL-1.1). Proyek ini **sangat muda** (berkasnya bertanggal akhir November 2026), jadi kunci versinya dan ulangi pengukuran sebelum memakainya. Intos asli ada di [muglug/intos](https://github.com/muglug/intos).

Yang harus dicocokkan bukan hanya lebar glyph:

1. **Metrik vertikal** (`hhea`, `OS/2`, bit `USE_TYPO_METRICS`): menentukan tinggi baris, jadi menentukan jumlah baris per halaman. Aptos memakai bit itu, dengan typo 0,939/−0,282 em.
2. **Kerning**: aktif di dokumen Word baru (KE-03). Kecocokan tabel kerning font pengganti **belum saya ukur**.
3. **Versi font**: Arial dan Times New Roman milik Office Mac memberi 13,4 pt lawan 13,8 pt pada ukuran 12 (catatan docxide). Nama font yang sama belum tentu berkas yang sama.

Dampak font semetrik pada LibreOffice: jumlah halaman naik sedikit (80,3% → 82,2%; 7 dokumen membaik, 2 memburuk), baris identik naik lebih jelas (83,8% → 88,9%).

Yang disertakan Write: Carlito, Caladea CF, Liberation, Intos, dan sejak 0.2.0 juga Gelasio, Sindar, Varda, Tulkas, Arimo Narrow, Arimo Black, dan Comic Relief CF. Sejak 0.3.0 juga huruf kanan-ke-kiri dari Arimo, Tinos, Celeborn, dan Curunir CF; banyak hurufnya lebih lebar daripada tempatnya sehingga saling menimpa, jadi `tools/rtl_fonts.py` menyempitkan gambarnya tanpa mengubah tempatnya. Saran lain: tampilkan peringatan bila dokumen memakai font tanpa pengganti semetrik; **jangan pernah mengganti nama font di dalam berkas**.

## B.7 Yang tidak bisa diketahui tanpa Word asli

1. Pengaruh driver printer pada tata letak Word Windows.
2. Beda Word Windows desktop, Word Mac, dan ekspor daring untuk dokumen yang sama. Tidak ada PDF Windows desktop di korpus yang terjangkau.
3. Pembulatan persis lebar kolom autofit, dan urutan penyusutannya pada tabel bersel gabungan.
4. Pilihan font pengganti Word saat font hilang, yang juga bergantung pada komputer pemakai.
5. Kamus dan pola pemenggalan Word, termasuk untuk bahasa Indonesia.
6. Apakah berkas simpanan aplikasi ini terbuka di Word tanpa pesan perbaikan.
7. Dampak MC1551147 pada dokumen mode lama.
8. Perilaku interaktif, misalnya AutoCorrect, AutoFormat, dan penggabungan format saat menempel.

**Bila suatu saat ada akses ke Word walau sebentar**, urutan ini memberi hasil terbanyak: (a) simpan 50 dokumen C sebagai PDF dari Word Windows desktop dan bandingkan dengan PDF yang ada; (b) uji enam aturan di A.16; (c) buka 100 berkas simpanan aplikasi ini dan catat pesan perbaikan. Word versi web gratis mungkin cukup untuk (c) dan sebagian (b); ini belum saya coba.

## B.8 Batas penelitian ini

- **Situs yang ditolak jaringan kerja** dan tidak saya akali: learn.microsoft.com, support.microsoft.com, ecma-international.org, git/wiki/bugs LibreOffice, huggingface.co, codeberg.org, archive.org, docs.aspose.com, dan beberapa lainnya. Isi dari situs itu hanya saya baca lewat ringkasan pencarian, dan sudah ditandai.
- **Edisi spesifikasi lama**: ECMA-376 edisi 4 (2012) dan [MS-OI29500]/[MS-DOCX] versi September 2015, dari salinan [stiv-yakovenko/docxSpec](https://github.com/stiv-yakovenko/docxSpec) yang tidak mencantumkan lisensi. Baca di sana, jangan salin ke repositori.
- **Aturan berstatus D** berasal dari dua proyek yang menyesuaikan kodenya dengan PDF Word. Saya memeriksa sendiri rumus tinggi baris, lebar glyph, dan keandalan bukti; aturan D lainnya belum saya uji ulang satu per satu.
- **Skor yang dipublikasikan pihak lain** (belum saya verifikasi): neurotic_docx_bench memberi LibreOffice 58,8/64,7, ONLYOFFICE 66,0/66,1, dan docxide-pdf 72,7/74,8 terhadap Word Mac/Windows, pada skala visual mereka sendiri. Skala itu tidak sebanding dengan angka di dokumen ini.

## B.9 Mengulang pengukuran

Skrip ada di `tools/riset-tata-letak/`. Path di dalamnya masih menunjuk ke folder kerja sementara, jadi sesuaikan sebelum dijalankan. Korpus tidak disimpan di repo; unduh ulang dengan `clone.sh` dan `co.sh`.

| Skrip | Fungsi |
|---|---|
| `clone.sh`, `co.sh` | Klon jarang dan ambil hanya .docx |
| `stats.py`, `sum.py` | Hitung metadata per berkas dan per repositori |
| `sample.py` | Bangun pul dan sampel A, B, B-penuh, C (benih 20261223) |
| `convert.py`, `base.py` | Konversi LibreOffice dan hitung kecocokan halaman |
| `convert_cf2.py`, `cmp_cf2.py`, `fine_cf2.py` | Ulangan dengan font semetrik penuh |
| `brk.py`, `pageref.py`, `words.py`, `truth.py` | Keandalan lrpb, TOC, hitungan kata, dan `Pages` |
| `fine.py`, `feat.py` | Kecocokan baris, paragraf, dan per fitur |
| `pitch.py`, `widths.py` | Rumus tinggi baris dan lebar glyph |
| `ceil.py` | Batas atas `Pages` setelah saringan |
| `dolan.py`, `convert_dolan.py` | Perbandingan dengan uji kecil Word Mac |

Commit yang dipakai: LibreOffice/core b45288a16f14, docxide-pdf a4f7f499b71e, dolanmiu/docx 718264c758f1, docx4j edd8d90cdde5, Docxodus bdbc40d7f959, Open-XML-SDK 431ab05cf160, OfficeIMO ee98e14a42b6, Aspose.Words-for-.NET 7d26beb22256, Open-Xml-PowerTools 536ca1fb4bcd, jubarte 79974a555793, poi a621a6d00469, superdoc fecb1c2b8523, neurotic_docx_bench 0a546d040ad6, compatifont 770afe0ccbc4.

## Sumber utama

- ECMA-376 Part 1, 3, 4 dan [MS-OI29500], [MS-DOCX], [MS-ODRAWXML]: salinan [stiv-yakovenko/docxSpec](https://github.com/stiv-yakovenko/docxSpec)
- [MS-DOCX] daring (ringkasan pencarian): [compatibilityMode](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/90138c4d-eb18-4edc-aa6c-dfb799cb1d0d), [allowHyphenationAtTrackBottom](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/e0c0663e-a5e7-4a44-8360-b0b5df1f43e6), [commentsIds](https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/02925842-a9e7-431b-8516-795e1407cff5)
- [sverrejb/docxide-pdf](https://github.com/sverrejb/docxide-pdf): `src/pdf/layout.rs`, `table_columns.rs`, `table_split.rs`, `footnotes.rs`, `positioning.rs`, `src/fonts/embed.rs`, `src/docx/paragraph.rs`, `SCORING.md`
- [dolanmiu/docx](https://github.com/dolanmiu/docx): `scripts/layout-probes/README.md`, `scripts/layout-probes/stops2/README.md`, `src/layout/paginate.ts`, `src/layout/column-widths.ts`, `docs/usage/layout.md`
- [LibreOffice/core](https://github.com/LibreOffice/core): `sw/source/core/layout/flowfrm.cxx`, `sw/source/core/text/itrform2.cxx`, `vcl/source/font/fontmetric.cxx`, `sw/source/writerfilter/dmapper/DomainMapper_Impl.cxx`
- [Google Fonts, metrik vertikal](https://googlefonts.github.io/gf-guide/metrics.html)
