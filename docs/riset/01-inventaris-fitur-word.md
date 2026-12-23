# Inventaris fitur Microsoft Word (desktop, Microsoft 365)

Tanggal riset: 23 Desember 2026. Lingkup: Word untuk Windows; Mac dan web hanya disebut bila berbeda.

## 1. Ringkasan

Tabel di bagian 2 memuat **424 fitur**: **342 kelas A**, **36 kelas B**, **46 kelas C**. Angka ini dihitung skrip dari tabel jadi.

| Kelas | S | M | L | XL | Jumlah | Porsi |
|---|---|---|---|---|---|---|
| A | 107 | 187 | 48 | 0 | 342 | 80,7% |
| B | 0 | 0 | 19 | 17 | 36 | 8,5% |
| C | 7 | 13 | 16 | 10 | 46 | 10,8% |
| Total | 114 | 200 | 83 | 27 | 424 | 100% |

Jadi "100% fitur Word" tidak bisa dicapai secara harfiah. Fitur kelas C hanya bisa dibuatkan padanannya. Kelas B sedikit barisnya, tetapi menurut penilaian saya justru di sanalah sebagian besar tenaga akan habis.

### Cara membaca

- **Kelas A**: bisa dibuat penuh dan berjalan offline oleh aplikasi independen.
- **Kelas B**: bisa dibuat, tetapi usahanya sangat besar; alasannya ada di kolom terakhir.
- **Kelas C**: bergantung pada layanan Microsoft atau komponen tertutup, jadi hanya padanan yang mungkin.
- **Usaha** adalah ukuran relatif, dengan anggapan model dokumen dan mesin tata letak sudah ada (keduanya dihitung di barisnya sendiri, F-04, F-05, dan W-01):
  - **S**: satu perintah di atas model yang sudah ada.
  - **M**: butuh dialog, data, atau logika tambahan sendiri.
  - **L**: satu subsistem.
  - **XL**: mesin tersendiri atau pekerjaan yang terus berjalan.
- **†**: saya tidak menemukan sumber terkini yang memastikan fitur ini masih ada di Word desktop, atau sumbernya sudah lama.

Kelas dan ukuran usaha adalah penilaian saya, bukan kutipan dari sumber.

### Batas pembuktian

- Halaman support.microsoft.com dan learn.microsoft.com tidak bisa dibuka langsung dari sesi ini karena jaringannya membatasi host. Isi sumber dibaca lewat kutipan dan ringkasan hasil pencarian web, bukan halaman penuh.
- Sumber di tiap kelompok mendukung fitur utama kelompok itu. Perintah umum (misalnya Bold atau Rotate) ditulis dari pengetahuan umum tentang Word dan tidak diberi sumber satu per satu.
- Beberapa perintah yang satu keluarga digabung dalam satu baris, jadi jumlah baris bukan jumlah tombol di Word.

### Jumlah per kelompok

| Kelompok | A | B | C | Jumlah |
|---|---|---|---|---|
| File & Backstage | 27 | 7 | 6 | 40 |
| Home | 43 | 1 | 1 | 45 |
| Insert | 23 | 4 | 5 | 32 |
| Draw | 7 | 2 | 0 | 9 |
| Design | 11 | 0 | 0 | 11 |
| Layout | 21 | 0 | 0 | 21 |
| References | 18 | 0 | 0 | 18 |
| Mailings | 15 | 1 | 1 | 17 |
| Review | 19 | 2 | 8 | 29 |
| View | 20 | 1 | 0 | 21 |
| Developer | 14 | 5 | 3 | 22 |
| Table Design dan Table Layout | 19 | 0 | 0 | 19 |
| Picture Format, Graphics Format, 3D Model | 14 | 2 | 1 | 17 |
| Shape Format | 11 | 0 | 0 | 11 |
| Chart Design dan Format | 12 | 4 | 1 | 17 |
| SmartArt Design dan Format | 5 | 3 | 0 | 8 |
| Equation | 9 | 1 | 1 | 11 |
| Header & Footer | 9 | 0 | 0 | 9 |
| Lintas fitur: penyuntingan dasar dan tipografi | 12 | 0 | 1 | 13 |
| Lintas fitur: Find & Replace | 7 | 0 | 0 | 7 |
| Lintas fitur: Fields | 9 | 2 | 0 | 11 |
| Lintas fitur: AutoCorrect, AutoFormat, Quick Parts | 8 | 0 | 1 | 9 |
| Lintas fitur: aksesibilitas | 2 | 1 | 0 | 3 |
| Lintas fitur: perlindungan | 7 | 0 | 3 | 10 |
| Lintas fitur: kolaborasi, Copilot, suara | 0 | 0 | 14 | 14 |

## 2. Tabel fitur

### 2.1 File & Backstage

Sumber:

- Format simpan: https://support.microsoft.com/en-us/word/file-formats-for-saving-documents
- PDF/XPS: https://support.microsoft.com/en-us/office/collab-files/save-or-convert-to-pdf-or-xps-in-office-desktop-apps
- buka PDF: https://support.microsoft.com/en-us/office/opening-pdfs-in-word-1d1d2acc-afa0-46ef-891d-b76bcd83d9c8
- pemulihan: https://support.microsoft.com/en-us/office/collab-files/save-back-up-and-recover-a-file-in-microsoft-office
- AutoSave: https://support.microsoft.com/en-us/word/turn-on-autosave
- cetak: https://support.microsoft.com/en-us/word/print-a-document-in-word
- inspeksi: https://support.microsoft.com/en-us/office/collab-files/remove-hidden-data-and-personal-information-by-inspecting-documents-presentations-or-workbooks
- kustomisasi ribbon: https://support.microsoft.com/en-us/word/customize-the-ribbon-in-word
- opsi: https://support.microsoft.com/en-us/word/word-options-advanced

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| F-01 | New > Blank document | Dokumen kosong baru | A | S |  |
| F-02 | Template .dotx/.dotm | Buat dari template dan simpan sebagai template | A | M |  |
| F-03 | Template online Microsoft | Katalog template unduhan | C | M | Katalog dan isinya milik Microsoft; padanan: katalog sendiri |
| F-04 | Open .docx/.docm | Membaca format utama Word | B | XL | Standar ribuan halaman, ditambah perilaku Word yang menyimpang ([MS-OI29500]) |
| F-05 | Save .docx tanpa merusak isi asing (round-trip) | Bagian yang tidak dikenali tetap utuh saat disimpan | B | XL | Semua ekstensi w14/w15/w16 harus dipertahankan |
| F-06 | Strict Open XML (.docx) | Varian Strict ISO/IEC 29500 | A | M |  |
| F-07 | Word 97-2003 (.doc) | Format biner lama, baca dan tulis | B | XL | Struktur biner [MS-DOC] yang sama sekali berbeda dari .docx |
| F-08 | Rich Text Format (.rtf) | Baca dan tulis RTF | B | L | Ratusan control word dan variasi antarversi |
| F-09 | OpenDocument (.odt) | Baca dan tulis ODF | B | L | Model berbeda; Word sendiri kehilangan sebagian fitur di .odt |
| F-10 | Plain Text (.txt) | Teks polos dengan pilihan encoding | A | S |  |
| F-11 | Web Page, Filtered, Single File (.htm/.mht) | Ekspor dan impor HTML | A | L |  |
| F-12 | Open PDF (PDF Reflow) | Mengubah PDF menjadi dokumen yang bisa disunting | B | XL | PDF tidak menyimpan struktur paragraf/tabel; harus ditebak |
| F-13 | Export > PDF | Ekspor PDF dengan font tertanam | A | L |  |
| F-14 | Opsi PDF | PDF/A, structure tags, bookmark dari heading, kata sandi | A | L |  |
| F-15 | Export > XPS | Ekspor XPS | A | M |  |
| F-16 | Save, Save As, Save a Copy, backup copy | Simpan, ganti nama/format, salinan cadangan | A | S |  |
| F-17 | AutoSave dan dokumen baru langsung di cloud | Simpan terus-menerus ke OneDrive/SharePoint | C | L | Hanya untuk berkas di layanan Microsoft; padanan: autosave lokal |
| F-18 | AutoRecover dan Recover Unsaved Documents | Salinan pemulihan berkala | A | M |  |
| F-19 | Version History | Melihat dan memulihkan versi lama | C | L | Bergantung OneDrive/SharePoint; padanan: riwayat versi lokal |
| F-20 | Recent / Pinned documents | Daftar dokumen terakhir | A | S |  |
| F-21 | Open dari OneDrive/SharePoint | Menelusuri penyimpanan cloud | C | M | API dan akun Microsoft |
| F-22 | Properties (bawaan dan Custom) | Judul, penulis, statistik, properti buatan sendiri | A | S |  |
| F-23 | Inspect Document | Mencari dan menghapus data tersembunyi | A | M |  |
| F-24 | Check Compatibility dan Convert | Laporan fitur hilang; naik ke format terkini | A | M |  |
| F-25 | Compatibility Mode | Tata letak meniru Word 2003-2010 | B | XL | Harus meniru beberapa generasi mesin tata letak |
| F-26 | Open and Repair | Memperbaiki berkas rusak | A | L |  |
| F-27 | Embed fonts in the file | Menanam font (penuh atau subset) | A | M |  |
| F-28 | Print dan Print Preview | Cetak dengan pratinjau | A | M |  |
| F-29 | Print: rentang halaman/seksi dan dupleks | Pilih halaman (p1s2), ganjil/genap, dua sisi | A | S |  |
| F-30 | Print: n pages per sheet, scale to paper | Beberapa halaman per lembar | A | M |  |
| F-31 | Print Markup, properties, styles | Cetak dengan/tanpa tanda revisi, atau daftar metadata | A | S |  |
| F-32 | Share (tautan dan izin) | Berbagi dengan orang lain | C | M | Tautan dan izin dikelola OneDrive/SharePoint |
| F-33 | Kirim sebagai lampiran email | Dokumen atau PDF ke klien email | A | S |  |
| F-34 | Blog post (Publish) † | Terbitkan ke layanan blog | A | M |  |
| F-35 | Account, lisensi, sign-in | Akun Microsoft 365 | C | S | Layanan identitas Microsoft |
| F-36 | Office Theme (tema antarmuka) | Warna antarmuka | A | S |  |
| F-37 | Word Options (General s.d. Advanced) | Ratusan pengaturan | A | L |  |
| F-38 | Customize Ribbon dan Quick Access Toolbar | Tab dan tombol sendiri, ekspor/impor setelan | A | M |  |
| F-39 | Trust Center | Lokasi tepercaya, penerbit, pengaturan makro | A | M |  |
| F-40 | Protected View | Buka berkas berisiko dalam mode terisolasi | A | M |  |

### 2.2 Home

Sumber:

- Pintasan dan perintah: https://support.microsoft.com/en-us/accessibility/word/keyboard-shortcuts-in-word
- tempel: https://support.microsoft.com/en-us/word/control-the-formatting-when-you-paste-text
- line & page breaks: https://support.microsoft.com/en-us/office/line-and-page-breaks-419441d0-0963-4cfe-a79f-57c83b92e5ae
- penomoran heading: https://support.microsoft.com/en-us/word/number-your-headings
- phonetic guide: https://support.microsoft.com/en-us/office/add-phonetic-guides-to-east-asian-text-c03ad8e4-799b-499e-89a2-c749fc5397e8
- RTL dan kashida: https://support.microsoft.com/en-us/office/using-right-to-left-languages-in-office-17d8a34d-36d6-49ad-b765-257cb7cd22e2
- cloud fonts: https://support.microsoft.com/en-us/office/cloud-fonts-in-office-f7b009fe-037f-45ed-a556-b5fe6ede6adb
- style dan inspeksi: https://www.addbalance.com/usersguide/styles.htm

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| H-01 | Cut / Copy / Paste | Papan klip dengan format kaya | A | M |  |
| H-02 | Paste Options dan Set Default Paste | Keep Source, Merge Formatting, Keep Text Only | A | M |  |
| H-03 | Paste Special | Tempel sebagai HTML, RTF, gambar, teks | A | M |  |
| H-04 | Paste Link | Tempel yang tetap tertaut ke sumber | B | L | Memakai OLE/DDE antaraplikasi |
| H-05 | Office Clipboard | Panel berisi beberapa item salinan | A | M |  |
| H-06 | Format Painter | Menyalin format | A | S |  |
| H-07 | Drag-and-drop dan Spike (Ctrl+F3) | Cara lain memindahkan teks | A | S |  |
| H-08 | Font dan Font Size | Huruf, ukuran, font ikut tema (+Body, +Headings) | A | S |  |
| H-09 | Font substitution | Pengganti saat font tidak ada | A | M |  |
| H-10 | Cloud fonts dan font bawaan (mis. Aptos) | Font unduhan Microsoft | C | M | Font berlisensi Microsoft; padanan: font terbuka yang lebarnya mirip |
| H-11 | Bold, Italic, Strikethrough, Subscript, Superscript | Format karakter dasar | A | S |  |
| H-12 | Underline (gaya dan warna) | Beragam garis bawah | A | S |  |
| H-13 | Text Effects | Outline, shadow, reflection, glow pada teks | A | L |  |
| H-14 | Text Highlight Color dan Font Color | Stabilo, warna huruf, warna tema, gradien | A | S |  |
| H-15 | Change Case, Small caps, All caps | Kapitalisasi | A | S |  |
| H-16 | Hidden text | Teks tersembunyi | A | S |  |
| H-17 | Clear All Formatting | Hapus format langsung | A | S |  |
| H-18 | Character Spacing dan Kerning | Scale, spacing, position, kerning | A | S |  |
| H-19 | OpenType features | Ligatures, number forms/spacing, stylistic sets | A | M |  |
| H-20 | Character Border, Shading, Enclose Characters | Kotak, latar, dan lingkaran pada huruf | A | S |  |
| H-21 | Phonetic Guide | Ruby/furigana di atas huruf | A | M |  |
| H-22 | Asian Layout | Horizontal in Vertical, Combine Characters, Two Lines in One | A | L |  |
| H-23 | Bullets | Daftar berpoin, termasuk simbol dan gambar | A | M |  |
| H-24 | Numbering dan Set Numbering Value | Daftar bernomor, mulai ulang, lanjutkan | A | M |  |
| H-25 | Multilevel List dan List Style | Sembilan tingkat yang bisa ditautkan ke style | A | L |  |
| H-26 | Align, Justify, Distributed | Perataan paragraf | A | M |  |
| H-27 | Justify Low / Medium / High (kashida) | Perataan aksara Arab | A | M |  |
| H-28 | Indents (left, right, first line, hanging, mirror) | Indentasi | A | S |  |
| H-29 | Line Spacing dan Spacing Before/After | Jarak baris dan antarparagraf | A | M |  |
| H-30 | Tabs dan leader | Left, center, right, decimal, bar | A | M |  |
| H-31 | Widow/Orphan control | Mencegah baris yatim | A | M |  |
| H-32 | Keep with next, Keep lines together, Page break before | Kendali letak paragraf di halaman | A | M |  |
| H-33 | Borders and Shading, Horizontal Line | Garis dan latar paragraf | A | M |  |
| H-34 | Sort (paragraf) | Urutkan teks, angka, tanggal | A | S |  |
| H-35 | Show/Hide ¶ | Tampilkan tanda format tersembunyi | A | M |  |
| H-36 | Left-to-Right / Right-to-Left paragraph | Teks dua arah (bidi) | A | L |  |
| H-37 | Styles gallery | Style siap pakai | A | M |  |
| H-38 | Jenis style: paragraph, character, linked, table, list | Pewarisan dan urutan prioritas format | A | L |  |
| H-39 | Create / Modify Style | Based on, next style, format | A | M |  |
| H-40 | Styles pane dan opsinya | Daftar style yang dipakai/disarankan | A | M |  |
| H-41 | Style Inspector | Membedakan format style dan langsung | A | M |  |
| H-42 | Reveal Formatting (Shift+F1) | Rincian format di kursor | A | M |  |
| H-43 | Manage Styles dan Organizer | Atur, batasi, dan salin style antar dokumen | A | M |  |
| H-44 | Update Style to Match Selection / Automatically update | Style mengikuti format langsung | A | S |  |
| H-45 | Select All, Objects, Similar Formatting | Pilih isi, objek, atau teks berformat sama | A | S |  |

### 2.3 Insert

Sumber:

- Gambar, ikon, stok: https://support.microsoft.com/en-us/office/insert-images-icons-and-more-in-microsoft-365-c7b78cdf-2503-4993-8664-851085c30fce
- model 3D: https://support.microsoft.com/en-us/office/get-creative-with-3d-models-ec5feb79-b0af-47f6-a885-151fcc88ac0a
- video: https://support.microsoft.com/en-us/word/insert-an-online-video-in-word
- kanvas: https://support.microsoft.com/en-us/word/add-a-drawing-to-a-document
- WordArt: https://support.microsoft.com/en-us/office/insert-wordart-c5070583-1ebe-4dc4-a41f-5e3729adce54
- tanda tangan: https://support.microsoft.com/en-us/office/security-privacy/add-or-remove-a-digital-signature-for-microsoft-365-files

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| I-01 | Cover Page | Galeri halaman sampul | A | M |  |
| I-02 | Blank Page dan Page Break | Halaman kosong dan ganti halaman | A | S |  |
| I-03 | Table dan Quick Tables | Sisip tabel dari kisi, dialog, atau galeri | A | S |  |
| I-04 | Draw Table / Eraser | Menggambar tabel bebas | A | M |  |
| I-05 | Convert Text to Table | Teks menjadi tabel | A | S |  |
| I-06 | Excel Spreadsheet | Lembar kerja tertanam | B | L | Butuh mesin spreadsheet atau Excel lewat OLE |
| I-07 | Pictures > This Device | Sisip atau tautkan gambar bitmap | A | M |  |
| I-08 | Gambar SVG | Vektor SVG | A | M |  |
| I-09 | Gambar EMF/WMF | Metafile Windows | A | L |  |
| I-10 | Stock Images dan 3D Models stok | Foto, stiker, ilustrasi, model 3D | C | M | Pustaka berlisensi untuk pelanggan Microsoft 365 |
| I-11 | Online Pictures | Cari gambar di web | C | S | Layanan pencarian Microsoft; padanan: layanan lain |
| I-12 | Icons | Pustaka ikon SVG | C | S | Konten daring Microsoft; padanan: set ikon terbuka |
| I-13 | Shapes | Galeri bentuk siap pakai | A | L |  |
| I-14 | Lines dan Connectors | Garis dan penghubung | A | M |  |
| I-15 | Drawing Canvas | Wadah beberapa bentuk | A | M |  |
| I-16 | 3D Models > This Device | Model 3D yang bisa diputar | B | L | Butuh perender 3D dan format penyimpanannya |
| I-17 | Screenshot dan Screen Clipping | Tangkap jendela atau sebagian layar | A | M |  |
| I-18 | Online Video | Video yang diputar di dokumen | B | L | Butuh webview dan layanan video pihak ketiga |
| I-19 | Get Add-ins (Office Store) | Toko add-in | C | L | Toko milik Microsoft |
| I-20 | Link | Ke web, berkas, email, heading, bookmark | A | S |  |
| I-21 | Bookmark | Penanda lokasi | A | S |  |
| I-22 | Cross-reference | Rujukan otomatis ke heading, gambar, nomor | A | M |  |
| I-23 | Header / Footer / Page Number galleries | Galeri desain kop, kaki, nomor | A | M |  |
| I-24 | Text Box | Kotak teks dan galerinya | A | M |  |
| I-25 | WordArt | Teks dekoratif | A | L |  |
| I-26 | Drop Cap | Huruf awal besar | A | M |  |
| I-27 | Signature Line | Baris tanda tangan | A | M |  |
| I-28 | Date & Time | Tanggal, bisa otomatis | A | S |  |
| I-29 | Object (OLE embed/link) | Objek aplikasi lain di dokumen | B | XL | Protokol OLE/COM Windows dan aplikasi asalnya |
| I-30 | Text from File | Gabung isi berkas lain | A | M |  |
| I-31 | Symbol dan Special Characters | Dialog simbol | A | M |  |
| I-32 | Loop component † | Komponen sinkron lintas aplikasi | C | L | Layanan Microsoft Loop |

### 2.4 Draw

Sumber:

- https://support.microsoft.com/en-us/office/draw-and-write-with-ink-in-office
- https://support.microsoft.com/en-us/office/convert-your-ink-to-shapes-and-math-equations-36fc0d83-ecdb-47d9-a844-c2b889820c59
- https://support.microsoft.com/en-us/office/replay-your-ink-strokes-in-office-fa4f044f-810b-43fe-b774-da04a0b37496
- gestur: https://support.microsoft.com/en-us/office/edit-your-document-with-natural-gestures-7edbcf8e-0004-484d-9b62-501a31c23ee9

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| D-01 | Pen, Pencil, Highlighter, Draw with Touch | Tinta digital dengan tekanan dan warna kustom | A | M |  |
| D-02 | Stroke Eraser / Point Eraser | Hapus goresan penuh atau sebagian | A | S |  |
| D-03 | Lasso Select | Pilih tinta | A | S |  |
| D-04 | Ruler (penggaris layar) | Garis lurus segala sudut | A | M |  |
| D-05 | Ink to Shape | Coretan menjadi bentuk rapi | A | L |  |
| D-06 | Ink to Math | Tulisan tangan menjadi persamaan | B | XL | Butuh model pengenalan tulisan matematika |
| D-07 | Ink Replay | Putar ulang urutan goresan | A | S |  |
| D-08 | Sunting dengan gestur pena | Coret untuk hapus, lingkari untuk pilih | B | L | Butuh pengenalan gestur dan tulisan tangan |
| D-09 | Penyimpanan tinta (InkML) | Tinta tersimpan di .docx | A | M |  |

### 2.5 Design

Sumber:

- https://support.microsoft.com/en-us/office/foundations-experiences/change-a-theme-and-make-it-the-default-in-word-or-excel
- setelan bawaan: https://support.microsoft.com/en-gb/office/change-the-default-settings-for-new-documents-430b4132-e129-46e4-97d2-19c326352c7f?ui=en-us&rs=en-gb&ad=gb
- border halaman: https://support.microsoft.com/en-us/word/training/add-a-border-to-a-page

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| DS-01 | Themes (.thmx) | Paket warna, font, efek; simpan dan muat | A | M |  |
| DS-02 | Document Formatting (Style Sets) | Ganti rupa seluruh dokumen | A | M |  |
| DS-03 | Theme Colors dan Theme Fonts | Palet dan pasangan font, bawaan atau sendiri | A | S |  |
| DS-04 | Theme Effects | Gaya garis, isian, bayangan | A | M |  |
| DS-05 | Paragraph Spacing | Jarak paragraf seluruh dokumen | A | S |  |
| DS-06 | Set as Default | Jadikan bawaan dokumen baru | A | S |  |
| DS-07 | Watermark (teks/gambar) | Tanda air | A | M |  |
| DS-08 | Page Color | Warna latar halaman | A | S |  |
| DS-09 | Page Color > Fill Effects | Gradien, tekstur, pola, gambar | A | M |  |
| DS-10 | Page Borders | Bingkai halaman per seksi | A | M |  |
| DS-11 | Art page borders | Bingkai bergambar; gambarnya harus dibuat ulang | A | M |  |

### 2.6 Layout

Sumber:

- Seksi: https://support.microsoft.com/en-us/word/use-section-breaks-to-change-the-layout-or-formatting-in-one-section-of-your-word-document
- buku: https://support.microsoft.com/en-us/word/create-a-booklet-or-book-in-word
- mirror margins: https://support.microsoft.com/en-us/office/set-mirror-margins-for-facing-pages-460c38d0-fc9e-4a11-9f2f-7b48f61aa9c0
- nomor baris: https://support.microsoft.com/en-us/office/add-or-remove-line-numbers-b67cd35e-422c-42eb-adc9-256ca9802e22
- bungkus teks: https://support.microsoft.com/en-us/word/wrap-text-and-move-pictures-in-word
- grup: https://support.microsoft.com/en-us/word/group-shapes-pictures-or-other-objects-in-word

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| L-01 | Margins, Mirror margins, Gutter | Tepi halaman, termasuk untuk buku | A | S |  |
| L-02 | Book fold | Urutan halaman untuk buklet | A | M |  |
| L-03 | Orientation per seksi | Potret dan lanskap dalam satu dokumen | A | M |  |
| L-04 | Size dan Paper source | Ukuran kertas dan baki | A | S |  |
| L-05 | Columns | Kolom, lebar berbeda, garis antara, penyeimbangan | A | L |  |
| L-06 | Column Break dan Text Wrapping Break | Ganti kolom; ganti baris di bawah gambar | A | S |  |
| L-07 | Section Breaks (Next, Continuous, Even, Odd) | Seksi dengan tata halaman sendiri | A | L |  |
| L-08 | Line Numbers | Nomor baris | A | M |  |
| L-09 | Hyphenation (Automatic, Manual, Options) | Pemenggalan kata | A | M |  |
| L-10 | Nonbreaking / Optional Hyphen, Nonbreaking Space | Karakter pengendali baris | A | S |  |
| L-11 | Vertical alignment halaman | Atas, tengah, rata, bawah | A | S |  |
| L-12 | Text Direction halaman | Teks vertikal Asia Timur | A | L |  |
| L-13 | Document Grid | Jumlah baris/karakter per halaman | A | M |  |
| L-14 | Position | Letak objek siap pakai | A | M |  |
| L-15 | Wrap Text | Square, Tight, Through, Top and Bottom, Behind, In Front | A | L |  |
| L-16 | Edit Wrap Points | Kontur bungkus teks | A | M |  |
| L-17 | Anchor dan opsinya | Lock anchor, move with text, allow overlap | A | M |  |
| L-18 | Posisi/ukuran relatif | Absolut, relatif, atau persen | A | M |  |
| L-19 | Bring Forward / Send Backward, Selection Pane | Urutan tumpukan dan daftar objek | A | S |  |
| L-20 | Align, Distribute, Alignment Guides, Grid | Meratakan objek dengan garis bantu | A | M |  |
| L-21 | Group / Ungroup, Rotate, Flip | Gabung, putar, balik objek | A | M |  |

### 2.7 References

Sumber:

- Catatan kaki: https://support.microsoft.com/en-us/word/add-footnotes-and-endnotes
- sitasi: https://support.microsoft.com/en-us/word/add-citations-in-a-word-document
- daftar gaya di objek model: https://learn.microsoft.com/en-us/office/vba/word/concepts/working-with-word/working-with-bibliographies
- indeks: https://support.microsoft.com/en-us/word/create-and-update-an-index
- nomor bab di caption: https://support.microsoft.com/en-us/word/add-chapter-numbers-to-captions-in-word

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| R-01 | Table of Contents otomatis | Daftar isi dari heading | A | L |  |
| R-02 | Custom Table of Contents | Tingkat, leader, style sumber, TC | A | M |  |
| R-03 | Update Table dan Add Text | Perbarui daftar isi; masukkan paragraf | A | S |  |
| R-04 | Insert Footnote | Catatan kaki dengan tata letak bawah halaman | A | L |  |
| R-05 | Insert Endnote | Catatan akhir dokumen/seksi | A | M |  |
| R-06 | Footnote options dan separators | Format nomor, mulai ulang, letak, garis pemisah | A | M |  |
| R-07 | Convert Notes, Next Footnote, Show Notes | Tukar jenis catatan dan navigasi | A | S |  |
| R-08 | Insert Citation / Edit Citation | Sitasi, nomor halaman, sembunyikan penulis | A | M |  |
| R-09 | Manage Sources | Master List dan Current List | A | M |  |
| R-10 | Citation styles | APA, MLA, Chicago, IEEE, ISO 690, GOST, dan berkas style tambahan | A | L |  |
| R-11 | Bibliography | Daftar pustaka otomatis | A | M |  |
| R-12 | Insert Caption | Label dan nomor gambar/tabel | A | M |  |
| R-13 | Caption labels, nomor bab, AutoCaption | Label sendiri dan caption otomatis | A | S |  |
| R-14 | Insert Table of Figures | Daftar gambar/tabel | A | M |  |
| R-15 | Mark Entry dan AutoMark | Tandai entri indeks, satu per satu atau dari berkas | A | S |  |
| R-16 | Insert Index | Indeks dengan kolom dan rentang halaman | A | M |  |
| R-17 | Mark Citation (hukum) | Tandai rujukan hukum | A | S |  |
| R-18 | Insert Table of Authorities | Daftar rujukan hukum | A | M |  |

### 2.8 Mailings

Sumber:

- https://support.microsoft.com/en-us/word/use-mail-merge-for-bulk-email-letters-labels-and-envelopes
- sumber data: https://support.microsoft.com/en-us/office/data-sources-you-can-use-for-a-mail-merge-9de322a6-f0f9-448d-a113-5fab317d9ef4
- aturan: https://support.microsoft.com/en-us/word/set-the-rules-for-a-mail-merge
- email: https://support.microsoft.com/en-us/word/use-mail-merge-in-word-to-send-bulk-email-messages

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| M-01 | Envelopes | Cetak amplop | A | M |  |
| M-02 | Labels | Cetak label, data ukuran per merek | A | M |  |
| M-03 | Start Mail Merge dan Wizard | Letters, E-mail, Envelopes, Labels, Directory | A | M |  |
| M-04 | Type a New List | Daftar penerima di dalam Word | A | M |  |
| M-05 | Existing List: Excel/CSV/tabel Word | Data dari berkas | A | M |  |
| M-06 | Existing List: Access/SQL/ODBC | Data dari basis data | B | L | Butuh driver OLE DB/ODBC pihak ketiga per sistem operasi |
| M-07 | Outlook Contacts | Data dari Outlook | C | M | Bergantung Outlook; padanan: impor vCard/CSV |
| M-08 | Edit Recipient List | Urutkan, saring, cari duplikat | A | M |  |
| M-09 | Insert Merge Field, Match Fields, Highlight | Sisip dan padankan kolom data | A | S |  |
| M-10 | Address Block dan Greeting Line | Alamat menurut negara dan salam | A | M |  |
| M-11 | Rules: If...Then...Else, Ask, Fill-in, Set Bookmark | Teks bersyarat dan pertanyaan | A | S |  |
| M-12 | Rules: Next Record, Skip Record If, Record # | Kendali dan nomor rekaman | A | S |  |
| M-13 | Update Labels | Salin tata letak ke semua label | A | S |  |
| M-14 | Preview Results, Find Recipient, Check for Errors | Pratinjau dan simulasi | A | S |  |
| M-15 | Finish: Edit Individual Documents / Print | Hasil ke dokumen baru atau printer | A | S |  |
| M-16 | Finish: Send Email Messages | Kirim lewat program email yang kompatibel MAPI | A | M |  |
| M-17 | Barcode fields (DISPLAYBARCODE, MERGEBARCODE) | QR dan barcode | A | M |  |

### 2.9 Review

Sumber:

- Ejaan/Editor: https://support.microsoft.com/en-us/word/microsoft-editor-checks-grammar-and-more-in-documents-mail-and-the-web
- keterbacaan: https://support.microsoft.com/en-us/word/get-your-document-s-readability-and-level-statistics-in-microsoft-word
- lacak perubahan: https://support.microsoft.com/en-us/word/accept-or-reject-tracked-changes-in-word
- komentar: https://support.microsoft.com/en-us/word/using-modern-comments-in-word
- mention: https://support.microsoft.com/en-us/word/use-mention-in-comments-to-tag-someone-for-feedback
- compare: https://support.microsoft.com/en-us/word/compare-document-differences-using-the-legal-blackline-option
- combine: https://support.microsoft.com/en-us/word/combine-document-revisions
- terjemah: https://support.microsoft.com/en-us/office/translate-text-into-a-different-language-287380e4-a56c-48a1-9977-f2dca89ce93f

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| V-01 | Spelling dan custom dictionary | Periksa ejaan dan kamus pribadi | A | M |  |
| V-02 | Grammar (aturan lokal) | Periksa tata bahasa tanpa internet | B | XL | Butuh aturan atau model per bahasa; mutu tidak akan sama |
| V-03 | Editor refinements | Clarity, conciseness, formality, vocabulary | C | XL | Model cloud Microsoft; padanan: model/aturan sendiri |
| V-04 | Editor Score | Skor tulisan | C | M | Rumus tidak dipublikasikan |
| V-05 | Thesaurus / Synonyms | Padanan kata | A | M |  |
| V-06 | Word Count dan readability statistics | Jumlah kata, Flesch, Flesch-Kincaid | A | S |  |
| V-07 | Set Proofing Language dan deteksi otomatis | Bahasa pemeriksa per teks | A | M |  |
| V-08 | Read Aloud | Membacakan teks sambil menyorot kata | A | M |  |
| V-09 | Translate Selection | Terjemah bagian terpilih | C | L | Layanan Translator Microsoft |
| V-10 | Translate Document | Terjemah satu dokumen | C | L | Layanan Translator Microsoft |
| V-11 | Comments: buat, hapus, navigasi | Komentar di margin | A | M |  |
| V-12 | Comment threads: Reply, Resolve, Reopen | Percakapan komentar | A | M |  |
| V-13 | Contextual view dan Comments pane | Dua tampilan komentar | A | M |  |
| V-14 | Comment reactions (Like) | Reaksi komentar | A | S |  |
| V-15 | Comments: @mention dengan notifikasi | Memanggil rekan lewat email | C | M | Butuh direktori dan email Microsoft 365 |
| V-16 | Assign task dari komentar | Komentar menjadi tugas | C | M | Butuh identitas Microsoft 365 |
| V-17 | Track Changes | Mencatat setiap sunting | B | XL | Menyentuh semua operasi: teks, tabel, format, objek, undo |
| V-18 | Track moves | Teks pindah dikenali sebagai pindah | A | L |  |
| V-19 | Track formatting | Catat perubahan format | A | M |  |
| V-20 | Just Mine / For Everyone, Lock Tracking | Cakupan dan kunci pelacakan | A | S |  |
| V-21 | Display for Review | Simple, All, No Markup, Original | A | L |  |
| V-22 | Show Markup | Saring jenis perubahan, orang, dan tinta | A | S |  |
| V-23 | Balloons | Balon di margin atau sebaris | A | M |  |
| V-24 | Reviewing Pane | Panel daftar revisi | A | M |  |
| V-25 | Accept / Reject | Satu, semua, atau yang tampak | A | M |  |
| V-26 | Compare (legal blackline) | Bandingkan dua dokumen, tampilkan sumbernya | A | L |  |
| V-27 | Combine | Gabungkan revisi beberapa orang | A | L |  |
| V-28 | Block Authors | Kunci bagian saat menulis bersama | C | S | Hanya bermakna di co-authoring Microsoft |
| V-29 | Linked Notes (OneNote) † | Catatan tertaut | C | S | Bergantung OneNote |

### 2.10 View

Sumber:

- Pintasan tampilan: https://support.microsoft.com/en-us/accessibility/word/keyboard-shortcuts-in-word
- beda desktop dan web: https://support.microsoft.com/en-us/word/differences-between-using-a-document-in-the-browser-and-in-word
- Immersive Reader: https://support.microsoft.com/en-us/accessibility/word/use-immersive-reader-in-word
- master document: https://wordmvp.com/FAQs/General/WhyMasterDocsCorrupt.htm

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| W-01 | Print Layout (mesin tata letak WYSIWYG) | Halaman tampil seperti hasil cetak | B | XL | Baris, halaman, tabel, catatan kaki, dan objek saling memengaruhi |
| W-02 | Read Mode | Mode baca berhalaman | A | M |  |
| W-03 | Read Mode: Object Zoom | Perbesar gambar/tabel | A | S |  |
| W-04 | Web Layout | Tampilan tanpa halaman | A | M |  |
| W-05 | Outline | Susun struktur heading | A | L |  |
| W-06 | Draft | Tampilan ringkas | A | M |  |
| W-07 | Focus | Sembunyikan antarmuka | A | S |  |
| W-08 | Immersive Reader: Column Width, Page Color, Text Spacing | Mode baca nyaman | A | M |  |
| W-09 | Immersive Reader: Line Focus | Sorot 1, 3, atau 5 baris | A | S |  |
| W-10 | Immersive Reader: Syllables | Pisah suku kata | A | M |  |
| W-11 | Page Movement dan Hide White Space | Arah gulir dan ruang antarhalaman | A | S |  |
| W-12 | Ruler dan Gridlines | Penggaris margin, tab, indentasi; kisi | A | M |  |
| W-13 | Navigation Pane (Headings, Pages) | Lompat dan seret heading; miniatur halaman | A | M |  |
| W-14 | Collapse / Expand Headings | Lipat bagian | A | M |  |
| W-15 | Zoom | Persen, lebar halaman, beberapa halaman | A | S |  |
| W-16 | New Window, Arrange All, Switch Windows | Beberapa jendela | A | M |  |
| W-17 | Split | Belah jendela | A | M |  |
| W-18 | View Side by Side + Synchronous Scrolling | Dua dokumen berdampingan | A | M |  |
| W-19 | Dark Mode / Switch Modes | Kanvas gelap atau terang | A | M |  |
| W-20 | Status bar | Informasi yang bisa dipilih | A | S |  |
| W-21 | Master Document / Subdocuments | Dokumen induk dan anak | A | L |  |

### 2.11 Developer

Sumber:

- Makro: https://support.microsoft.com/en-us/word/create-or-run-a-macro
- blokir makro: https://learn.microsoft.com/en-us/microsoft-365-apps/security/internet-macros-blocked
- tanda tangan makro: https://support.microsoft.com/en-us/office/digitally-sign-your-vba-macro-project-956e9cc8-bbf6-4365-8bfa-98505ecd1c01
- [MS-OVBA]: https://learn.microsoft.com/en-us/openspecs/office_file_formats/ms-ovba/48857f65-f088-4d03-8004-fcf722406293
- content controls: https://learn.microsoft.com/en-us/office/client-developer/word/content-controls-in-word
- Word JavaScript API: https://learn.microsoft.com/en-us/javascript/api/requirement-sets/word/word-api-requirement-sets?view=word-js-preview
- ActiveX: https://support.microsoft.com/en-au/office/activex-controls-are-disabled-by-default-in-microsoft-365-and-office-2024-9cae60f8-478c-42c6-978c-eca072525d64

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| E-01 | VBA runtime | Menjalankan makro VBA | B | XL | Interpreter bahasa lengkap dan pemanggilan pustaka Windows |
| E-02 | Word object model | Objek Document, Range, Selection, dst. | B | XL | Sangat luas; makro lama bergantung pada perilaku rincinya |
| E-03 | Visual Basic Editor | Editor kode dan debugger | B | XL | IDE tersendiri |
| E-04 | UserForms | Formulir dialog VBA | B | L | Perancang dan perender kontrol MSForms |
| E-05 | Record Macro | Merekam langkah menjadi kode | B | L | Semua perintah harus bisa ditulis sebagai kode VBA |
| E-06 | Macros (jalankan, tugaskan ke tombol) | Kelola makro | A | S |  |
| E-07 | Simpan utuh proyek VBA | Makro tidak hilang saat .docm disimpan | A | S |  |
| E-08 | Macro security dan tanda tangan proyek | Blokir makro internet, penerbit tepercaya | A | M |  |
| E-09 | COM Add-ins / VSTO | Add-in lama | C | XL | Terikat biner Word dan COM Windows |
| E-10 | Office Add-ins (Office.js) | Add-in berbasis web | C | XL | Pustaka, host, dan toko milik Microsoft; padanan: API plugin sendiri |
| E-11 | Document Template dan Global templates | Lampirkan template, template startup | A | M |  |
| E-12 | Rich Text / Plain Text content control | Isian teks | A | M |  |
| E-13 | Picture content control | Isian gambar | A | S |  |
| E-14 | Building Block Gallery content control | Pilih blok siap pakai | A | S |  |
| E-15 | Combo Box, Drop-Down, Date Picker, Check Box | Isian pilihan, tanggal, centang | A | M |  |
| E-16 | Repeating Section content control | Bagian yang bisa digandakan | A | M |  |
| E-17 | Group content control | Kunci sekelompok isi | A | S |  |
| E-18 | Content control properties dan Design Mode | Judul, tag, kunci, placeholder, tampilan | A | M |  |
| E-19 | XML Mapping Pane | Isian terikat ke Custom XML | A | L |  |
| E-20 | Legacy Forms | Text, check box, drop-down field | A | M |  |
| E-21 | Frames (Insert Frame) | Bingkai lama | A | M |  |
| E-22 | ActiveX Controls | Kontrol Windows di dokumen | C | XL | Komponen COM Windows; Microsoft mematikannya secara bawaan |

### 2.12 Table Design dan Table Layout

Sumber:

- Gabung/pecah sel: https://support.microsoft.com/en-us/word/merge-or-split-cells-in-a-table
- konversi: https://support.microsoft.com/en-us/word/convert-text-to-a-table-or-a-table-to-text
- formula: https://support.microsoft.com/en-us/word/use-a-formula-in-a-word-table
- perilaku tblLayout di Word: https://learn.microsoft.com/en-us/openspecs/office_standards/ms-oi29500/b27e9e3a-fa72-4ac0-9929-2b5971588b2b

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| T-01 | Table Style Options | Header Row, Total Row, Banded, First/Last Column | A | M |  |
| T-02 | Table Styles gallery | Rupa tabel siap pakai | A | M |  |
| T-03 | New Table Style | Style tabel buatan sendiri | A | L |  |
| T-04 | Shading, Borders, Border Painter | Latar dan garis tepi sel | A | M |  |
| T-05 | Select dan View Gridlines | Pilih bagian tabel; garis bantu | A | S |  |
| T-06 | Table Properties | Ukuran, perataan, indentasi, alt text | A | M |  |
| T-07 | Insert / Delete rows, columns, cells | Tambah dan hapus | A | M |  |
| T-08 | Merge Cells, Split Cells, Split Table | Gabung dan pecah | A | M |  |
| T-09 | AutoFit (Contents, Window, Fixed) | Lebar kolom otomatis | A | L |  |
| T-10 | Distribute Rows/Columns dan seret batas | Atur ukuran | A | S |  |
| T-11 | Alignment sel, Cell Margins, spacing | Sembilan posisi dan jarak | A | S |  |
| T-12 | Text Direction sel | Teks tegak | A | M |  |
| T-13 | Sort (tabel) | Urutkan sampai tiga kunci | A | M |  |
| T-14 | Repeat Header Rows | Judul berulang tiap halaman | A | M |  |
| T-15 | Allow row to break across pages | Baris boleh terbelah | A | M |  |
| T-16 | Convert to Text | Tabel menjadi teks | A | S |  |
| T-17 | Formula | SUM(ABOVE) dan fungsi lain | A | M |  |
| T-18 | Nested tables | Tabel di dalam sel | A | L |  |
| T-19 | Text wrapping (tabel mengambang) | Teks mengalir di samping tabel | A | L |  |

### 2.13 Picture Format, Graphics Format, 3D Model

Sumber:

- https://support.microsoft.com/en-us/office/make-a-picture-transparent-in-word-128bfdb6-9906-4f9d-b4c6-e5aa22ba082f
- efek artistik: https://support.microsoft.com/en-us/office/apply-an-artistic-effect-to-a-picture-1d4bf84a-ab8b-4b3e-be78-78b0ed9f4ede
- warna: https://support.microsoft.com/en-us/office/graphics-visuals/change-the-color-of-a-picture
- SVG: https://support.microsoft.com/en-us/office/graphics-visuals/edit-svg-images-in-microsoft-365
- alt text: https://support.microsoft.com/en-US/Accessibility/office-accessibility/everything-you-need-to-know-to-write-effective-alt-text

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| G-01 | Remove Background | Buang latar foto | A | L |  |
| G-02 | Corrections | Ketajaman, kecerahan, kontras | A | M |  |
| G-03 | Color | Saturation, Color Tone, Recolor | A | M |  |
| G-04 | Transparency dan Set Transparent Color | Tembus pandang | A | S |  |
| G-05 | Artistic Effects | Sketsa, lukisan, buram, dll. | A | L |  |
| G-06 | Compress, Change, Reset, Save as Picture | Kelola berkas gambar | A | S |  |
| G-07 | Picture Styles dan Picture Border | Bingkai siap pakai dan garis tepi | A | M |  |
| G-08 | Effects: Shadow, Reflection, Glow, Soft Edges | Efek dua dimensi | A | L |  |
| G-09 | Effects: Bevel dan 3-D Rotation | Efek tiga dimensi | B | L | Butuh model cahaya dan bahan yang meniru Office |
| G-10 | Picture Layout | Gambar menjadi SmartArt | A | S |  |
| G-11 | Alt Text | Teks alternatif, tanda dekoratif | A | S |  |
| G-12 | Automatic alt text | Deskripsi gambar otomatis | C | M | Layanan AI Microsoft; padanan: model lokal |
| G-13 | Crop | Potong gambar | A | S |  |
| G-14 | Crop to Shape / Aspect Ratio | Potong mengikuti bentuk | A | S |  |
| G-15 | Size dan Lock Aspect Ratio | Ukuran | A | S |  |
| G-16 | Convert to Shape (SVG) | Ikon menjadi bentuk Office | A | L |  |
| G-17 | 3D Model Views, Pan & Zoom | Sudut pandang model 3D | B | L | Bagian dari perender 3D |

### 2.14 Shape Format

Sumber:

- https://support.microsoft.com/en-us/office/add-shapes-0e492bb4-3f91-43b5-803f-dd0998e0eb89
- https://support.microsoft.com/en-us/office/add-a-fill-or-effect-to-a-shape-or-text-box-28d8dc7f-5bc2-4f83-bb07-615f84ca77d1
- https://support.microsoft.com/en-us/office/change-the-shape-of-wordart-in-word-58236545-dd22-469a-9d6a-63ace800c2d9

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| S-01 | Change Shape | Ganti bentuk | A | S |  |
| S-02 | Edit Points | Ubah titik kurva | A | L |  |
| S-03 | Adjust handles | Gagang kuning pengubah proporsi | A | M |  |
| S-04 | Shape Styles dan Shape Effects | Gaya siap pakai; mesin efek sama dengan gambar | A | M |  |
| S-05 | Shape Fill dan Shape Outline | Warna, gradien, pola, garis, panah | A | M |  |
| S-06 | Teks dalam bentuk | Add Text, Text Direction, Align Text, AutoFit, margin | A | M |  |
| S-07 | Create Link / Break Link | Teks mengalir antar kotak | A | L |  |
| S-08 | WordArt Styles | Text Fill, Outline, Effects | A | M |  |
| S-09 | Text Effects > Transform | Teks melengkung dan bergelombang | A | L |  |
| S-10 | Connector glue di kanvas | Garis menempel pada bentuk | A | M |  |
| S-11 | Bentuk lama VML | Tampilkan dan simpan bentuk format lama | A | L |  |

### 2.15 Chart Design dan Format

Sumber:

- Jenis chart: https://support.microsoft.com/en-us/excel/available-chart-types-in-office
- ChartEx (chart jenis baru): https://learn.microsoft.com/en-us/openspecs/office_standards/ms-odrawxml/5d0d453e-adac-43be-a797-59b9916593dd

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| C-01 | Mesin chart DrawingML | Sumbu, skala, label, tata letak | B | XL | Ribuan kombinasi opsi dan tata letak label otomatis |
| C-02 | Column / Bar | Batang tegak dan mendatar | A | M |  |
| C-03 | Line / Area | Garis dan luas | A | M |  |
| C-04 | Pie / Doughnut | Lingkaran | A | M |  |
| C-05 | XY Scatter / Bubble | Sebaran | A | M |  |
| C-06 | Stock dan Radar | Saham dan jaring | A | M |  |
| C-07 | Surface dan varian 3-D | Permukaan dan chart 3D | B | L | Butuh proyeksi dan pencahayaan 3D |
| C-08 | Combo (dua sumbu) | Gabungan jenis | A | M |  |
| C-09 | Treemap / Sunburst | Hierarki | A | M |  |
| C-10 | Histogram, Pareto, Box & Whisker, Waterfall, Funnel | Chart jenis baru (ChartEx) | A | M |  |
| C-11 | Map chart † | Peta wilayah | C | L | Data peta dari layanan daring |
| C-12 | Edit Data | Lembar data kecil dan buku kerja tertanam | B | L | Butuh pembaca/penulis .xlsx dan kisi data |
| C-13 | Chart tertaut ke Excel | Data dari berkas Excel | B | L | Butuh Excel/OLE atau pembaca .xlsx |
| C-14 | Select Data, Switch Row/Column, Change Type, Template | Atur seri dan jenis | A | S |  |
| C-15 | Add Chart Element | Judul, legenda, label, garis kisi | A | M |  |
| C-16 | Trendline dan Error Bars | Garis tren dan galat | A | M |  |
| C-17 | Chart Styles, Quick Layout, Format pane | Rupa cepat dan format rinci | A | M |  |

### 2.16 SmartArt Design dan Format

Sumber:

- Jenis: https://support.microsoft.com/en-us/office/choose-a-smartart-graphic-e9a7a134-f8a5-4251-aba2-93f96b88644d
- daftar tata letak: https://support.microsoft.com/en-us/office/graphics-visuals/all-smartart-graphics-described
- algoritma berbasis XML: https://learn.microsoft.com/en-us/archive/msdn-magazine/2007/february/create-custom-smartart-graphics-for-use-in-the-2007-office-system

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| Z-01 | Mesin tata letak SmartArt | Menghitung posisi bentuk dari definisi XML | B | XL | Bahasa tata letak DiagramML dengan banyak algoritma dan batasan |
| Z-02 | Galeri tata letak bawaan | List, Process, Cycle, Hierarchy, Relationship, Matrix, Pyramid, Picture | B | L | Tiap tata letak berupa definisi XML tersendiri buatan Microsoft |
| Z-03 | Tampilkan SmartArt dari gambar cadangan | Membaca hasil gambar yang tersimpan di berkas | A | M |  |
| Z-04 | Text Pane | Isi SmartArt lewat daftar berpoin | A | M |  |
| Z-05 | Add Shape, Promote, Demote, Move, RTL | Ubah susunan | A | M |  |
| Z-06 | Organization chart layout | Bagan organisasi dan asisten | A | M |  |
| Z-07 | Change Colors, Reset Graphic, Convert to Shapes | Warna, kembalikan, jadikan bentuk biasa | A | S |  |
| Z-08 | SmartArt Styles | Gaya termasuk 3D | B | L | Bergantung mesin efek 3D |

### 2.17 Equation

Sumber:

- https://support.microsoft.com/en-us/word/training/write-an-equation-or-formula
- pintasan dan format linear: https://support.microsoft.com/en-us/accessibility/office-accessibility/use-keyboard-to-work-with-equations
- Math in Office: https://devblogs.microsoft.com/math-in-office/officemath/
- Equation Editor lama: https://support.microsoft.com/en-us/word/equation-editor

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| Q-01 | Mesin tata letak matematika (OMML) | Menyusun rumus setara buku teks | B | XL | Aturan tipografi matematika dan tabel MATH OpenType |
| Q-02 | Equation gallery | Rumus siap pakai dan simpanan sendiri | A | S |  |
| Q-03 | Structures | Fraction, Script, Radical, Integral, Matrix, dst. | A | L |  |
| Q-04 | Symbols dan Math AutoCorrect | Galeri simbol; `\alpha` menjadi simbol | A | S |  |
| Q-05 | UnicodeMath | Ketik rumus format linear Office | A | L |  |
| Q-06 | LaTeX | Ketik rumus dengan sintaks LaTeX | A | L |  |
| Q-07 | Professional / Linear, Inline / Display | Ubah bentuk tampil | A | M |  |
| Q-08 | Equation Options | Pemenggalan, perataan, batas integral | A | M |  |
| Q-09 | Equation arrays dan nomor persamaan | Rumus sejajar dan bernomor | A | M |  |
| Q-10 | Font Cambria Math | Font matematika bawaan | C | S | Font berlisensi Microsoft; padanan: font matematika terbuka |
| Q-11 | Objek Equation Editor 3.0 lama | Tampilkan sebagai gambar | A | S |  |

### 2.18 Header & Footer

Sumber:

- https://support.microsoft.com/en-us/word/configure-headers-and-footers-for-different-sections-of-a-word-document
- Link to Previous: https://support.microsoft.com/en-us/office/link-to-previous-7b3bb5d6-d7e5-44fe-b2f1-ec71f8d9f193
- nomor halaman per seksi: https://support.microsoft.com/en-us/word/customize-page-numbers-and-their-formats-in-different-word-document-sections

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| K-01 | Area sunting header/footer | Isi kop dan kaki, termasuk gambar dan tabel | A | M |  |
| K-02 | Link to Previous | Ikut seksi sebelumnya, per jenis header | A | M |  |
| K-03 | Different First Page | Halaman pertama berbeda, per seksi | A | S |  |
| K-04 | Different Odd & Even Pages | Ganjil/genap berbeda, seluruh dokumen | A | S |  |
| K-05 | Format Page Numbers | Format, mulai dari, nomor bab | A | M |  |
| K-06 | Header/Footer position dan Alignment Tab | Jarak dari tepi; tab ikut lebar halaman | A | S |  |
| K-07 | Document Info dan Page X of Y | Penulis, nama berkas, NUMPAGES, SECTIONPAGES | A | S |  |
| K-08 | Judul berjalan (STYLEREF) | Heading terkini di kop | A | M |  |
| K-09 | Previous / Next, Show Document Text | Navigasi antar header | A | S |  |

### 2.19 Lintas fitur: penyuntingan dasar dan tipografi

Sumber:

- Pintasan dan mode pilih: https://support.microsoft.com/en-us/accessibility/word/keyboard-shortcuts-in-word
- algoritma baris Word tidak terdokumentasi (sumber proyek LibreOffice/Collabora, bukan Microsoft): https://numbertext.org/typography/
- kinsoku: https://learn.microsoft.com/en-us/openspecs/office_standards/ms-oe376/1ed6a072-e2ec-4b71-a42d-20f007bd097d

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| X1-01 | Undo, Redo, Repeat (F4) | Batal, ulang, dan ulangi untuk semua operasi | A | L |  |
| X1-02 | Extend mode (F8), pilih blok, pilihan majemuk | Mode pilih khusus | A | M |  |
| X1-03 | Go To | Lompat ke halaman, seksi, baris, bookmark | A | S |  |
| X1-04 | Aksara kompleks (Arab, Thai, India) | Pembentukan huruf | A | L |  |
| X1-05 | Pemenggalan baris Asia Timur (kinsoku) | Aturan awal dan akhir baris | A | M |  |
| X1-06 | Paginasi identik 1:1 dengan Word | Baris dan halaman jatuh persis sama | C | XL | Algoritma Word tidak dipublikasikan dan font bawaannya berlisensi; hanya bisa didekati |
| X1-07 | KeyTips, pintasan bawaan, Customize Keyboard | Semua perintah lewat keyboard | A | M |  |
| X1-08 | Mini Toolbar dan menu konteks | Perintah di dekat kursor | A | S |  |
| X1-09 | Live Preview | Pratinjau format saat menunjuk | A | M |  |
| X1-10 | Search box (Tell Me) | Cari perintah | A | M |  |
| X1-11 | Touch Mode | Antarmuka untuk sentuhan | A | S |  |
| X1-12 | Bahasa antarmuka | Terjemahan UI | A | L |  |
| X1-13 | Normal template | Setelan bawaan semua dokumen | A | M |  |

### 2.20 Lintas fitur: Find & Replace

Sumber:

- https://support.microsoft.com/en-us/word/training/find-and-replace-text-in-word
- wildcard: https://wordmvp.com/FAQs/General/UsingWildcards.htm
- karakter khusus: https://wordmvp.com/FAQs/General/FindingSpecialCharacters.htm

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| X2-01 | Find di Navigation Pane | Cari cepat dengan sorotan | A | S |  |
| X2-02 | Advanced Find | Huruf besar, kata utuh, awalan, akhiran | A | M |  |
| X2-03 | Sounds like / Find all word forms | Cari mirip bunyi atau bentuk kata (Inggris) | A | M |  |
| X2-04 | Use wildcards | Pola pencarian, kelompok, rujuk balik `\1` | A | M |  |
| X2-05 | Find by format/style | Cari berdasarkan format | A | M |  |
| X2-06 | Replace dengan format dan kode khusus (^p, ^&, ^c) | Ganti sekaligus memformat | A | M |  |
| X2-07 | Find in (header, footnotes, text boxes) | Batasi lingkup | A | S |  |

### 2.21 Lintas fitur: Fields

Sumber:

- Daftar field: https://support.microsoft.com/en-us/word/list-of-field-codes-in-word
- enumerasi: https://learn.microsoft.com/en-us/office/vba/api/word.wdfieldtype
- pembaruan: https://support.microsoft.com/en-us/word/update-fields

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| X3-01 | Mesin field | Sisip, bersarang, lihat kode, perbarui (F9), kunci, lepas | A | L |  |
| X3-02 | Switch format (`\*`, `\#`, `\@`) | Format angka, tanggal, huruf | A | M |  |
| X3-03 | Tanggal dan waktu | DATE, TIME, CREATEDATE, SAVEDATE, PRINTDATE | A | S |  |
| X3-04 | Info dokumen | AUTHOR, FILENAME, TITLE, DOCPROPERTY, DOCVARIABLE | A | S |  |
| X3-05 | Rujukan | REF, PAGEREF, NOTEREF | A | M |  |
| X3-06 | Penomoran | SEQ, LISTNUM, AUTONUM | A | M |  |
| X3-07 | Formula (=) dan EQ | Hitungan dan rumus lama | A | M |  |
| X3-08 | Logika dan aksi | IF, COMPARE, SET, QUOTE, MACROBUTTON, GOTOBUTTON | A | S |  |
| X3-09 | INCLUDETEXT / INCLUDEPICTURE | Isi dari berkas luar | A | M |  |
| X3-10 | LINK / DDE / DDEAUTO | Data langsung dari aplikasi lain | B | L | OLE dan DDE Windows |
| X3-11 | DATABASE | Tabel hasil kueri basis data | B | L | Butuh driver basis data |

### 2.22 Lintas fitur: AutoCorrect, AutoFormat, Quick Parts

Sumber:

- AutoFormat: https://support.microsoft.com/en-us/word/turn-on-or-off-automatic-bullets-or-numbering-in-word
- tanda kutip: https://support.microsoft.com/en-us/office/smart-quotes-in-word-and-powerpoint-702fc92e-b723-4e3d-b2cc-71dedaf2f343
- Quick Parts: https://support.microsoft.com/en-us/word/quick-parts
- https://support.microsoft.com/en-us/word/use-quick-parts-and-autotext-in-word-and-outlook
- Text Predictions menjadi opt-in (berita): https://www.techrepublic.com/article/news-microsoft-word-similarity-checker-retirement/

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| X4-01 | AutoCorrect | Daftar salah ketik, kapital, pengecualian | A | S |  |
| X4-02 | AutoFormat: smart quotes, fractions, ordinals, dashes | Ganti karakter otomatis | A | S |  |
| X4-03 | AutoFormat: lists, border lines, tables, links | Struktur otomatis saat mengetik | A | S |  |
| X4-04 | AutoFormat satu dokumen | Rapikan dokumen sekaligus | A | M |  |
| X4-05 | Text Predictions | Saran kata berikutnya | C | L | Model Microsoft; padanan: model bahasa lokal |
| X4-06 | AutoText dan Save Selection to Gallery | Potongan isi siap pakai | A | S |  |
| X4-07 | Building Blocks Organizer | Kelola semua galeri | A | M |  |
| X4-08 | Document Property quick parts | Isian yang tersambung ke properti | A | S |  |
| X4-09 | Isi galeri bawaan | Sampul, kop, kotak teks siap pakai; desain harus dibuat sendiri | A | M |  |

### 2.23 Lintas fitur: aksesibilitas

Sumber:

- Aturan pemeriksa: https://support.microsoft.com/en-us/office/rules-for-the-accessibility-checker-651e08f2-0fc3-4e10-aaca-74b4a67101c1
- panduan: https://support.microsoft.com/en-us/accessibility/office-accessibility/improve-accessibility-with-the-accessibility-checker

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| X5-01 | Accessibility Checker | Alt text, header tabel, kontras; juga sambil bekerja | A | M |  |
| X5-02 | Dukungan pembaca layar | Isi dokumen terbaca oleh Narrator, NVDA, dll. | B | XL | Kanvas buatan sendiri harus memaparkan teks kaya ke API aksesibilitas tiap OS |
| X5-03 | Kontras tinggi dan skala UI | Tema kontras sistem | A | S |  |

### 2.24 Lintas fitur: perlindungan

Sumber:

- Restrict Editing: https://support.microsoft.com/en-us/office/allow-changes-to-parts-of-a-protected-word-document-187ed01c-8795-43e1-9fd0-c9fca419dadf
- read only: https://support.microsoft.com/en-us/word/make-a-document-read-only-in-word
- enkripsi [MS-OFFCRYPTO]: https://learn.microsoft.com/en-us/openspecs/office_file_formats/ms-offcrypto/9e61da63-8ddb-4c0a-b25d-f85d990f44c8?redirectedfrom=MSDN
- label: https://learn.microsoft.com/en-us/purview/sensitivity-labels-office-apps
- tanda tangan: https://support.microsoft.com/en-us/office/security-privacy/add-or-remove-a-digital-signature-for-microsoft-365-files

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| X6-01 | Encrypt with Password | Enkripsi saat buka | A | M |  |
| X6-02 | Password to modify | Kata sandi untuk menyunting | A | S |  |
| X6-03 | Mark as Final / Always Open Read-Only | Anjuran hanya-baca | A | S |  |
| X6-04 | Restrict Editing: jenis suntingan | Read only, comments, tracked changes, forms | A | M |  |
| X6-05 | Restrict Editing: exceptions | Bagian yang tetap boleh disunting | A | M |  |
| X6-06 | Restrict Formatting | Batasi style yang boleh dipakai | A | M |  |
| X6-07 | Digital signature tak terlihat | Tanda tangan sertifikat | A | L |  |
| X6-08 | Restrict Access (IRM) | Izin per orang, larang cetak/salin | C | XL | Azure Rights Management |
| X6-09 | Sensitivity labels | Label kerahasiaan dan enkripsi | C | XL | Microsoft Purview |
| X6-10 | Dynamic watermark | Tanda air berisi identitas pembaca | C | M | Bagian dari label Purview |

### 2.25 Lintas fitur: kolaborasi, Copilot, suara

Sumber:

- Co-authoring: https://support.microsoft.com/en-us/sharepoint/get-started-with-sharepoint/document-collaboration-and-co-authoring
- versi: https://support.microsoft.com/en-us/word/use-versioning-with-word
- Copilot: https://support.microsoft.com/en-us/word/copilot/draft-and-add-content-with-copilot-in-word
- https://support.microsoft.com/en-us/word/copilot/rewrite-text-with-copilot-in-word
- https://support.microsoft.com/en-us/word/copilot/create-a-summary-of-your-document-with-copilot-in-word
- https://learn.microsoft.com/en-us/microsoft-365/copilot/release-notes
- Dictate: https://support.microsoft.com/en-us/word/dictate-your-documents-in-word-for-the-web
- Transcribe: https://support.microsoft.com/en-us/word/transcribe-your-recordings
- daftar layanan daring: https://learn.microsoft.com/en-us/microsoft-365-apps/privacy/connected-experiences

| No | Fitur | Fungsi | Kelas | Usaha | Alasan / catatan |
|---|---|---|---|---|---|
| X7-01 | Co-authoring waktu nyata | Beberapa orang menyunting bersama | C | XL | Butuh OneDrive/SharePoint; padanan: server sinkronisasi sendiri |
| X7-02 | Presence dan kursor rekan | Lihat siapa di mana | C | L | Bagian dari co-authoring |
| X7-03 | Check Out / Check In | Kunci berkas di pustaka | C | S | SharePoint |
| X7-04 | Copilot: draft | Menulis draf dari perintah | C | XL | Model dan lisensi Microsoft; padanan: model lain |
| X7-05 | Copilot: rewrite dan tone | Menulis ulang teks terpilih | C | L | Model dan lisensi Microsoft; padanan: model lain |
| X7-06 | Copilot: summarize | Ringkas dokumen | C | L | Model dan lisensi Microsoft; padanan: model lain |
| X7-07 | Copilot: chat tentang dokumen | Tanya jawab isi | C | L | Model dan lisensi Microsoft; padanan: model lain |
| X7-08 | Copilot: Visualize as table | Teks menjadi tabel | C | M | Model dan lisensi Microsoft; padanan: model lain |
| X7-09 | Copilot: Edit with Copilot / Agent Mode | Copilot menyunting dokumen langsung | C | XL | Model dan lisensi Microsoft, ditambah akses alat ke dokumen |
| X7-10 | Copilot: Reference a file | Memakai berkas organisasi | C | L | Data Microsoft 365 |
| X7-11 | Copilot: agents | Agen khusus di panel | C | L | Copilot Studio |
| X7-12 | Dictate | Ucapan menjadi teks | C | L | Layanan suara Microsoft; padanan: model lokal |
| X7-13 | Dictate: voice commands | Perintah format lewat suara | C | M | Layanan suara Microsoft; padanan: model lokal |
| X7-14 | Transcribe | Rekaman menjadi transkrip | C | L | Layanan Microsoft dengan kuota menit |

## 3. Fitur yang sudah atau sedang dihapus Microsoft

Fitur ini tidak dihitung di tabel. Tim tidak perlu mengejarnya demi kesetaraan dengan Word terkini.

| Fitur | Status | Sumber |
|---|---|---|
| Similarity Checker | Dihentikan 3 Oktober 2026 menurut MC1466753. Satu salinan pengumuman menulis 2027. | https://mc.merill.net/message/MC1466753 |
| Sebagian setelan kompatibilitas lama | Mulai dihapus di Windows Desember 2026 (MC1551147). Microsoft tidak menyebut setelan yang mana. Dokumen lama bisa berubah tata letak. | https://mc.merill.net/message/MC1551147 |
| Smart Lookup | Dijadwalkan berhenti mulai 1 Januari 2025 menurut spanduk di halaman dukungan Microsoft. | https://support.microsoft.com/en-us/office/get-insights-into-what-you-re-working-on-with-smart-lookup-debf2083-5ac0-4739-8667-ae2467bec044?ui=en-US&rs=en-US&ad=US |
| Resume Assistant | Sudah dihapus. | https://support.microsoft.com/topic/444ff6f0-ef74-4a9c-9091-ffd7a9d1917a |
| Equation Editor 3.0 | Dihapus Januari 2018, diganti editor persamaan baru. | https://support.microsoft.com/en-us/word/equation-editor |
| Transform to Web Page (Sway) | Kabarnya dihapus 30 September 2025; hanya ada sumber sekunder. | https://www.hubsite365.com/en-ww/crm-pages/turn-word-documents-into-web-pages-in-minutes-f5cf7d20-cb2c-4626-958e-d4d4428d428a.htm |
| Membuka berkas WordPerfect | Sedang dihentikan November 2026 s.d. Februari 2027 menurut pengumuman TI Ohio State University. Office Watch menulis kemampuan itu sudah tidak ada. Pengumuman Microsoft sendiri tidak saya temukan. | https://it.osu.edu/news/2026/12/01/microsoft-365-new-features-updates-and-retirements ; https://office-watch.com/2026/open-wordperfect-files-in-word/ |

Merge Shapes bukan fitur Word. Perintah itu ada di PowerPoint; keterangan bahwa Word tidak memilikinya berasal dari jawaban forum (anekdotal): https://learn.microsoft.com/en-us/answers/questions/5186954/no-merge-shapes-button-available-in-word-365-for-m

## 4. Fitur dengan usaha terbesar (XL)

Diambil skrip dari tabel di bagian 2.

| No | Fitur | Kelas | Mengapa besar |
|---|---|---|---|
| F-04 | Open .docx/.docm | B | Standar ribuan halaman, ditambah perilaku Word yang menyimpang ([MS-OI29500]) |
| F-05 | Save .docx tanpa merusak isi asing (round-trip) | B | Semua ekstensi w14/w15/w16 harus dipertahankan |
| F-07 | Word 97-2003 (.doc) | B | Struktur biner [MS-DOC] yang sama sekali berbeda dari .docx |
| F-12 | Open PDF (PDF Reflow) | B | PDF tidak menyimpan struktur paragraf/tabel; harus ditebak |
| F-25 | Compatibility Mode | B | Harus meniru beberapa generasi mesin tata letak |
| I-29 | Object (OLE embed/link) | B | Protokol OLE/COM Windows dan aplikasi asalnya |
| D-06 | Ink to Math | B | Butuh model pengenalan tulisan matematika |
| V-02 | Grammar (aturan lokal) | B | Butuh aturan atau model per bahasa; mutu tidak akan sama |
| V-03 | Editor refinements | C | Model cloud Microsoft; padanan: model/aturan sendiri |
| V-17 | Track Changes | B | Menyentuh semua operasi: teks, tabel, format, objek, undo |
| W-01 | Print Layout (mesin tata letak WYSIWYG) | B | Baris, halaman, tabel, catatan kaki, dan objek saling memengaruhi |
| E-01 | VBA runtime | B | Interpreter bahasa lengkap dan pemanggilan pustaka Windows |
| E-02 | Word object model | B | Sangat luas; makro lama bergantung pada perilaku rincinya |
| E-03 | Visual Basic Editor | B | IDE tersendiri |
| E-09 | COM Add-ins / VSTO | C | Terikat biner Word dan COM Windows |
| E-10 | Office Add-ins (Office.js) | C | Pustaka, host, dan toko milik Microsoft; padanan: API plugin sendiri |
| E-22 | ActiveX Controls | C | Komponen COM Windows; Microsoft mematikannya secara bawaan |
| C-01 | Mesin chart DrawingML | B | Ribuan kombinasi opsi dan tata letak label otomatis |
| Z-01 | Mesin tata letak SmartArt | B | Bahasa tata letak DiagramML dengan banyak algoritma dan batasan |
| Q-01 | Mesin tata letak matematika (OMML) | B | Aturan tipografi matematika dan tabel MATH OpenType |
| X1-06 | Paginasi identik 1:1 dengan Word | C | Algoritma Word tidak dipublikasikan dan font bawaannya berlisensi; hanya bisa didekati |
| X5-02 | Dukungan pembaca layar | B | Kanvas buatan sendiri harus memaparkan teks kaya ke API aksesibilitas tiap OS |
| X6-08 | Restrict Access (IRM) | C | Azure Rights Management |
| X6-09 | Sensitivity labels | C | Microsoft Purview |
| X7-01 | Co-authoring waktu nyata | C | Butuh OneDrive/SharePoint; padanan: server sinkronisasi sendiri |
| X7-04 | Copilot: draft | C | Model dan lisensi Microsoft; padanan: model lain |
| X7-09 | Copilot: Edit with Copilot / Agent Mode | C | Model dan lisensi Microsoft, ditambah akses alat ke dokumen |

Sepuluh terbesar di antara yang bisa dibuat sendiri (kelas B), urutan menurut penilaian saya:

1. Mesin tata letak Print Layout.
2. Baca dan simpan .docx tanpa kehilangan isi.
3. VBA: runtime, model objek, dan editornya.
4. Track Changes di semua jenis operasi.
5. Berkas .doc biner.
6. Mesin persamaan.
7. Mesin chart.
8. Mesin SmartArt.
9. Objek OLE.
10. PDF Reflow.

## 5. Yang tidak bisa ditiru persis

- **Paginasi identik dengan Word.** Proyek tipografi LibreOffice/Collabora menyatakan algoritma pemenggalan baris Word berubah tanpa dokumentasi setelah standar ODF dan OOXML terbit, sehingga font dengan lebar yang sama pun tidak menjamin hasil sama. Sumber: https://numbertext.org/typography/ . Word 2013 juga memakai "smart justify" yang bisa merapatkan spasi: https://www.libreoffice.org/bugzilla/show_bug.cgi?id=119908
- **Font bawaan Microsoft**, misalnya Aptos dan Cambria Math. Saya tidak menemukan pernyataan resmi yang mengizinkan Aptos disebarkan bersama aplikasi lain; jawaban forum Microsoft menyarankan tidak memakainya di luar Office (anekdotal). Sumber: https://learn.microsoft.com/en-us/answers/questions/5292671/does-microsoft-intend-to-distribute-the-aptos-font
- **Copilot, Editor refinements, Translator, Dictate, Transcribe.** Microsoft menggolongkan Dictation, Transcribe, dan Translator sebagai "connected experiences" yang menganalisis isi secara daring. Sumber: https://learn.microsoft.com/en-us/microsoft-365-apps/privacy/connected-experiences
- **Co-authoring, AutoSave, dan Version History versi Microsoft.** Ketiganya mensyaratkan berkas di OneDrive atau SharePoint. Sumber: https://support.microsoft.com/en-us/sharepoint/get-started-with-sharepoint/document-collaboration-and-co-authoring
- **IRM dan sensitivity labels.** Enkripsi dan izinnya diatur Azure Rights Management. Sumber: https://learn.microsoft.com/en-us/purview/sensitivity-labels
- **ActiveX, COM add-ins, dan Office Add-ins.** ActiveX hanya ada di Windows desktop dan kini dimatikan secara bawaan. Sumber: https://techcommunity.microsoft.com/blog/microsoft365insiderblog/activex-disabled-by-default-in-microsoft-365/4403157
- **Pustaka daring**: template, Stock Images, ikon, model 3D. Isinya milik atau berlisensi Microsoft.

## 6. Bagian logika Word yang sulit dipahami

Tidak ada sumber yang saya temukan yang mengukur peringkat kesulitan ini. Urutannya penilaian saya. Kolom "Jenis" membedakan dokumentasi Microsoft, situs Word MVP atau pakar lama, dan forum (anekdotal). Kolom terakhir adalah usulan saya.

| No | Yang membingungkan | Yang sebenarnya terjadi | Sumber dan jenis | Usulan desain |
|---|---|---|---|---|
| 1 | Menghapus section break mengubah kop, margin, atau kolom teks di atasnya | Format seksi disimpan di pemisah pada akhir seksi. Saat dihapus, teks di atasnya ikut format seksi sesudahnya | Microsoft: https://support.microsoft.com/en-us/word/delete-a-section-break ; MVP: https://wordmvp.com/FAQs/Formatting/WorkWithSections.htm | Tampilkan seksi sebagai blok bernama; tanya format mana yang dipertahankan |
| 2 | Format berubah sendiri atau tidak seragam | Style dan format langsung bertumpuk. Ctrl+Spasi dan Ctrl+Q menghapus lapisan yang berbeda | Pakar: https://www.addbalance.com/usersguide/styles.htm | Tunjukkan asal tiap format dan satu tombol untuk kembali ke style |
| 3 | Gambar melompat | Objek mengambang terikat pada jangkar di sebuah paragraf. Bila paragraf pindah halaman, gambar ikut pindah | Microsoft: https://support.microsoft.com/en-us/word/wrap-text-and-move-pictures-in-word ; forum (anekdotal): https://learn.microsoft.com/en-us/answers/questions/5281188/how-does-word-image-placement-work | Gambarkan jangkar; pilihan "ikut teks" atau "tetap di halaman" |
| 4 | Penomoran bertingkat rusak | Nomor berasal dari definisi daftar, bukan dari heading. Satu style di dua tingkat atau dua daftar berbeda memecah urutan | MVP: https://wordmvp.com/FAQs/Numbering/NumberingExplained/NumberingInAction/HeadingNumbering.htm ; pakar: https://shaunakelly.com/word/numbering/numbering20072010.html | Satu panel yang memasangkan tingkat dan style |
| 5 | Mengubah satu header mengubah header lain | Link to Previous aktif sejak seksi dibuat dan berlaku terpisah untuk tiap jenis header. Different First Page per seksi, sedangkan Odd & Even berlaku sedokumen | Microsoft: https://support.microsoft.com/en-us/office/link-to-previous-7b3bb5d6-d7e5-44fe-b2f1-ec71f8d9f193 ; pakar: https://www.addbalance.com/usersguide/sections2007.htm | Peta header per seksi; tampilkan halaman yang akan ikut berubah |
| 6 | Tanda tersembunyi (¶, tab, pemisah) menentukan hasil, tetapi tidak terlihat | Tanda ¶ menyimpan format paragrafnya. Tanda bulat hitam di margin berarti ada setelan seperti Keep with next | Pakar: http://wordfaqs.ssbarnhill.com/NonprintChars.htm | Tampilkan penyebab hanya di tempat yang relevan |
| 7 | Tabel melompat ke halaman baru atau judulnya tidak berulang | Judul hanya berulang bila barisnya teratas dan tabel tidak dibungkus teks. Keep with next atau tinggi baris tetap dapat mendorong tabel | Forum (anekdotal, jawaban konsisten): https://learn.microsoft.com/en-us/answers/questions/5241910/header-row-not-repeating-in-table-office-365 , https://learn.microsoft.com/en-us/answers/questions/5593333/word-how-to-stop-a-long-table-from-starting-on-a-n | Jelaskan alasan pindah halaman dan beri tombol perbaikan |
| 8 | Daftar isi dan nomor rujukan basi | Daftar isi dan rujukan adalah field. Banyak yang baru berubah setelah F9 atau saat mencetak | Microsoft: https://support.microsoft.com/en-us/word/update-fields ; https://support.microsoft.com/en-us/word/some-fields-are-updated-while-other-fields-are-not | Perbarui otomatis; beri tanda bila basi |
| 9 | Tata letak berbeda di komputer lain | Word memakai ukuran huruf dari driver printer aktif dan mengganti font yang tidak ada | Forum (anekdotal): https://learn.microsoft.com/en-us/answers/questions/4806045/why-does-my-document-layout-change-on-different-co | Tata letak tidak bergantung printer; peringatan font hilang |
| 10 | Hasil tempel membawa format asing | Ada tiga mode tempel. Bawaan untuk tempelan dari program lain menjadi Merge Formatting sejak versi 2405 | Microsoft: https://support.microsoft.com/en-us/word/control-the-formatting-when-you-paste-text ; https://techcommunity.microsoft.com/blog/microsoft365insiderblog/updated-default-paste-option-in-word-for-windows/4225168 | Pratinjau hasil tempel |
| 11 | Perubahan yang dikira hilang muncul lagi | No Markup hanya menyembunyikan. Mematikan Track Changes tidak menghapus revisi lama | Microsoft: https://support.microsoft.com/en-us/word/accept-or-reject-tracked-changes-in-word | Tanda jelas "masih ada n revisi" sebelum berbagi |
| 12 | Garis, daftar, atau tautan muncul sendiri | AutoFormat As You Type mengubah ketikan. Garis dari tiga tanda hubung adalah border paragraf | Microsoft: https://support.microsoft.com/en-us/word/insert-a-horizontal-line | Tawarkan, jangan langsung ubah; mudah dibatalkan |
| 13 | Halaman kosong terakhir tidak bisa dihapus | Word mewajibkan satu paragraf setelah tabel, dan paragraf itu bisa jatuh ke halaman baru | Microsoft: https://support.microsoft.com/en-us/word/delete-a-page-in-word?ui=en-us&rs=en-us&ad=us ; pakar: http://wordfaqs.ssbarnhill.com/BlankPage.htm | Sembunyikan paragraf wajib itu bila kosong |
| 14 | Indentasi, tab, dan margin tertukar | Indentasi dan tab milik paragraf, margin milik seksi. Penanda di penggaris mirip | Pakar: https://www.addbalance.com/usersguide/basic_formatting.htm | Beri label saat penanda diseret |
| 15 | Master Document merusak dokumen | Word menggabung setelan yang saling bertentangan dari banyak berkas | MVP: https://wordmvp.com/FAQs/General/WhyMasterDocsCorrupt.htm | Buat sebagai buku berbab yang hanya merujuk berkas |

Petunjuk prioritas: di data pemakaian Word 2003, lima perintah tersering adalah Paste, Save, Copy, Undo, dan Bold. Sumber: https://learn.microsoft.com/en-us/archive/blogs/jensenh/no-distaste-for-paste-why-the-ui-part-7 . Sebuah blog pihak ketiga menyebut porsinya sekitar 32% dari semua perintah; angka itu tidak saya temukan di tulisan aslinya: https://blog.granneman.com/2008/02/21/the-most-popular-commands-in-word . Datanya lama.

## 7. Standar OOXML yang penting untuk kesetiaan .docx

### 7.1 Dokumen standar

| Dokumen | Isi | Edisi dan ukuran yang disebut sumber | Sumber |
|---|---|---|---|
| ISO/IEC 29500-1 (ECMA-376 Part 1) | Bahasa markup utama dan konformansi Strict | Edisi 2016: 5.024 halaman. ECMA edisi 5, Desember 2016 | https://www.iso.org/standard/71691.html ; https://ecma-international.org/publications-and-standards/standards/ecma-376/ |
| ISO/IEC 29500-2 (Part 2) | Open Packaging Conventions: paket ZIP, relasi, content type | ECMA edisi 5, Desember 2021. Jumlah halaman tidak ditemukan | https://ecma-international.org/publications-and-standards/standards/ecma-376/ |
| ISO/IEC 29500-3 (Part 3) | Markup Compatibility and Extensibility | ECMA edisi 5, Desember 2015. Jumlah halaman tidak ditemukan | https://ecma-international.org/publications-and-standards/standards/ecma-376/ |
| ISO/IEC 29500-4 (Part 4) | Transitional Migration Features untuk kompatibilitas lama | Edisi 2016: 1.533 halaman. Rancangan edisi 5: 459 halaman | https://www.iso.org/standard/71692.html ; https://www.iso.org/standard/85627.html |
| [MS-DOCX] | Ekstensi Word di luar standar | Revisi 23.0, 18 Agustus 2026 | https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/b839fe1f-e1ca-4fa6-8c26-5954d0abbccd |
| [MS-OI29500] | Cara Office menerapkan standar dan di mana ia menyimpang | Revisi 25.0, 18 Agustus 2026 | https://learn.microsoft.com/en-us/openspecs/office_standards/ms-oi29500/1fd4a662-8623-49c0-82f0-18fa91b413b8 |
| [MS-ODRAWXML] | Ekstensi gambar: bentuk, grup, kanvas, ChartEx, skema SVG dan model 3D | Tidak dicatat | https://learn.microsoft.com/en-us/openspecs/office_standards/ms-odrawxml/87221dc8-13de-4885-89b8-429c078ed191 |
| [MS-OFFCRYPTO] | Enkripsi kata sandi | Tidak dicatat | https://learn.microsoft.com/en-us/openspecs/office_file_formats/ms-offcrypto/2d1c4f2c-7a2a-4133-998f-f3373f00d542 |
| [MS-OVBA] | Penyimpanan proyek VBA | Tidak dicatat | https://learn.microsoft.com/en-us/openspecs/office_file_formats/ms-ovba/48857f65-f088-4d03-8004-fcf722406293 |

**Edisi baru.** ISO sedang mengganti Part 1 edisi 2016. Halaman edisi 2016 mencatat penarikan pada 9 Desember 2026 dan penggantinya ISO/IEC 29500-1:2026, tetapi halaman edisi baru masih menulis "Under publication". Periksa statusnya sebelum membeli atau mengutip standar: https://www.iso.org/standard/85626.html

**Transitional lebih penting daripada Strict.** Library of Congress menjelaskan varian Transitional sebagai Part 1 ditambah perbedaan di Part 4: https://www.loc.gov/preservation/digital/formats/fdd/fdd000397.shtml . Word memperlakukan "Strict Open XML Document" sebagai pilihan simpan terpisah: https://support.microsoft.com/en-us/word/file-formats-for-saving-documents

### 7.2 Bab yang paling berpengaruh pada .docx

Nomor bab bertanda ‡ berasal dari pengetahuan umum tentang standar dan tidak dicek di sesi ini. Yang lain terlihat di halaman [MS-OI29500] atau [MS-DOCX].

| Bab | Isi | Mengapa penting |
|---|---|---|
| Part 1 §17.3 ‡ | Paragraf dan run | Inti teks dan format |
| Part 1 §17.4 | Tabel | Lebar kolom dan pemecahan halaman |
| Part 1 §17.5 ‡ | Structured document tags, custom XML | Content controls |
| Part 1 §17.6 ‡ | Seksi | Margin, kolom, orientasi |
| Part 1 §17.7 | Style dan urutan prioritasnya (§17.7.2) | Salah urutan berarti format salah di seluruh dokumen |
| Part 1 §17.9 ‡ | Penomoran | Daftar bertingkat |
| Part 1 §17.10 ‡ | Header dan footer | Pewarisan antarseksi |
| Part 1 §17.11 | Catatan kaki dan akhir | Tata letak bawah halaman |
| Part 1 §17.13 | Anotasi: komentar, revisi, bookmark | Track Changes |
| Part 1 §17.15 ‡ | Pengaturan dokumen | Compatibility mode |
| Part 1 §17.16 | Field dan hyperlink | Daftar isi, rujukan, mail merge |
| Part 1 §20–21 | DrawingML: gambar, bentuk, chart, diagram | Gambar, chart, SmartArt |
| Part 1 §22.1 ‡ | Office Math (OMML) | Persamaan |
| Part 4 §14 | VML dan setelan kompatibilitas lama | Berkas lama dan bentuk lama |

### 7.3 Contoh Word berbeda dari standar

- **Tata letak tabel**: Word mengabaikan pengecualian `tblLayout` bila tidak berada di baris pertama tabel. Sumber: https://learn.microsoft.com/en-us/openspecs/office_standards/ms-oi29500/b27e9e3a-fa72-4ac0-9929-2b5971588b2b
- **Tinggi baris**: untuk aturan `exact`, Word menambahkan padding bawah sel terbesar di baris itu. Sumber: https://learn.microsoft.com/en-us/openspecs/office_standards/ms-oi29500/5919e0bd-e6ce-477e-8d66-0e5282f5c506
- **Letak catatan kaki**: Word membaca setelan di tingkat seksi dan mengabaikan setelan di tingkat dokumen. Sumber: https://learn.microsoft.com/en-us/openspecs/office_standards/ms-oi29500/5e9e5e99-e043-4691-baec-1b732916259b
- **Style tabel**: `overrideTableStyleFontSizeAndJustification` mengubah siapa yang menang antara style tabel dan style paragraf bawaan. Nilai bawaannya false. Sumber: https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/2690d8ad-f5b8-4cd1-863e-6f67117898c3
- **compatibilityMode**: nilai 11, 12, 14, dan 15 menandai kumpulan fitur yang berbeda; bila tidak ada, bawaannya 12. Sumber: https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/90138c4d-eb18-4edc-aa6c-dfb799cb1d0d

### 7.4 Batas Word yang layak dijadikan ukuran uji

| Batas | Nilai | Sumber |
|---|---|---|
| Teks dokumen, tanpa gambar | 32 MB | https://learn.microsoft.com/en-GB/office/troubleshoot/word/operating-parameter-limitation |
| Berkas terbesar yang bisa dibuka | 512 MB | sama |
| Definisi style | 4.079 | sama |
| Daftar (list) | 2.047 | sama |
| Subdokumen di master document | 255 | sama |
| Kolom tabel | 63 | https://learn.microsoft.com/en-us/sql/reporting-services/report-builder/exporting-to-microsoft-word-report-builder-and-ssrs?view=sql-server-ver17 |

## 8. Yang tidak bisa saya pastikan

- Jumlah pasti tata letak SmartArt dan jumlah pasti jenis field. Sumbernya ada, tetapi daftar penuhnya tidak terbaca.
- Nasib panel Researcher di tab References dan perintah Present Online. Tidak ada sumber yang menjelaskannya, jadi keduanya tidak masuk tabel.
- Fitur bertanda † di tabel.
- Cakupan lisensi Copilot. Halaman Microsoft menyebut nama lisensi yang berbeda-beda.
- Apakah Text Predictions berjalan di cloud atau lokal. Saya menggolongkannya C karena modelnya milik Microsoft.
- Status paten dan lisensi untuk menerapkan format Microsoft. Ini tidak diperiksa.
