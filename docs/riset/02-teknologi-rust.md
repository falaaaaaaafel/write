# Pilihan teknologi Rust untuk pengolah kata sekelas Word

Tanggal data: 23 Desember 2026. Versi, tanggal rilis, dan lisensi diambil dari crates.io; status pemeliharaan dilihat dari commit terakhir di GitHub.

Tanda bukti yang dipakai:

- **[DIUJI]**: dijalankan di mesin ini (Linux x86-64, X11 virtual, Vulkan perangkat lunak/llvmpipe, tanpa GPU).
- **[SUMBER]**: dibaca di kode sumber atau dokumentasi versi yang disebut, tidak dijalankan.
- **[KLAIM]**: pernyataan proyek itu sendiri, tidak diperiksa.

Tidak ada yang diuji di Windows, macOS, Wayland, atau GPU sungguhan.

## 0. Ringkasan dan saran

**Saran: GPUI 0.3 untuk antarmuka, dengan mesin dokumen buatan sendiri yang tidak bergantung pada GPUI.** Di dalam mesin itu: parley (teks), ooxmlsdk (baca/tulis .docx), Loro (model dan undo), krilla (PDF), spellbook dan harper (ejaan dan tata bahasa).

Tiga alasan utama:

1. **Pembaca layar.** Kanvas buatan sendiri di GPUI terbaca sebagai teks lengkap dengan posisi kursor. Kanvas yang sama di Slint hanya terbaca sebagai kotak isian berlabel, tanpa teks. [DIUJI]
2. **IME.** GPUI menyediakan kontrak masukan teks yang lengkap untuk editor buatan sendiri. Di Slint, IME ke kanvas hanya bisa lewat fitur `unstable-winit-030`. Keduanya berhasil di Linux. [DIUJI]
3. **.docx.** `docx-rs` dan `docx-rust` merusak berkas pengguna saat disimpan ulang. `ooxmlsdk` hampir tidak menghilangkan apa pun. [DIUJI]

Mesin tata letak halaman harus ditulis sendiri pada jalur mana pun, kecuali mengambil kode dari proyek lain (jalur C).

### Dampak lisensi GPL-3.0-or-later

Aplikasi ini terbuka di bawah GPL-3.0-or-later, jadi komponen GPL-3.0, LGPL, MPL-2.0, Apache-2.0, MIT, dan BSD boleh dipakai. Yang tetap bermasalah:

| Komponen | Masalah |
|---|---|
| Pola pemenggalan bahasa Indonesia `hyph-id.tex` | Tertulis "GPL, version 2" tanpa "or later", jadi **tidak bisa digabung dengan GPL-3.0**. Pola ini juga ikut di dalam crate `hyphenation` 0.8.4, padahal crate itu mengaku Apache/MIT. [SUMBER] |
| `hyph_id_ID.dic` dari LibreOffice | Tidak punya keterangan lisensi atau asal di berkasnya. Jangan dipakai sebelum asalnya jelas. [SUMBER] |
| `mupdf` 0.8.0 | AGPL-3.0. Boleh digabung dengan GPL-3.0, tetapi menambah kewajiban AGPL untuk bagian itu. Tidak perlu, karena ada `hayro` dan `pdfium-render`. |
| Slint | Pakai pilihan GPL-3.0-only. Kode aplikasi tetap boleh GPL-3.0-or-later, tetapi program jadinya terikat GPL versi 3 saja. |
| ElyOffice | AGPL-3.0, dan mesinnya LibreOfficeKit. Hanya dilihat dari daftar di web; repositorinya tidak bisa dibuka. |

Ini pembacaan teknis atas teks lisensi, bukan nasihat hukum.

## 1. Tiga jalur yang layak

| | A. GPUI + mesin sendiri (saran) | B. Slint + kanvas Vello | C. Membangun di atas mesin yang sudah ada |
|---|---|---|---|
| Lisensi | Apache-2.0 | GPL-3.0-only (atau bebas royalti/komersial) | MIT/Apache-2.0 (WordCraft, rdocx, ooxmlsdk), MIT (F-Office) |
| Kanvas halaman | Berhasil, digambar glif demi glif [DIUJI] | Berhasil, tekstur Vello di dalam `Image` [DIUJI] | Tergantung proyek |
| IME | Berhasil, API resmi [DIUJI] | Berhasil, API tidak stabil [DIUJI] | WordCraft memakai egui [SUMBER] |
| Pembaca layar | Teks dan kursor terbaca [DIUJI] | Tidak terbaca; perlu cermin `TextInput` [DIUJI] | WordCraft mengirim isi kanvas ke AccessKit, belum dicoba dengan pembaca layar nyata [KLAIM] |
| Blur latar (efek kaca) | Tidak ada di dalam jendela [SUMBER] | Ada, berfungsi [DIUJI] | - |
| Risiko terbesar | API berubah sebelum 1.0; teks berputar tidak didukung langsung | Aksesibilitas dokumen | Kode sangat besar, muda, cepat berubah |

### Jalur A: risiko dan penanganannya

- **API belum stabil.** Jarak 0.2.2 ke 0.3.0 adalah 14 bulan dan membawa perubahan yang memutus kode lama. README-nya menyatakan tidak ada jaminan versi Rust minimum dan mengikuti rilis stabil terbaru. **GPUI 0.3.0 gagal dibangun dengan rustc 1.97 yang terpasang** (`trim_prefix` belum stabil) dan berhasil dengan 1.100.0. [DIUJI] Kunci versi dengan `rust-toolchain.toml` dan `=0.3.0`.
- **`paint_glyph` hanya menerima posisi, font, glif, ukuran, dan warna** (`src/window.rs:5672`). Tidak ada parameter rotasi atau sumbu font variabel. Teks vertikal, WordArt, dan kotak teks miring perlu digambar sebagai path, atau diraster dulu dengan `vello_cpu` lalu dikirim sebagai gambar. [SUMBER]
- **Tidak ada impor tekstur GPU lintas platform.** `paint_surface` hanya untuk macOS/iOS. [SUMBER]
- **Pemetaan font.** Uji saya mencocokkan font parley ke GPUI lewat nama keluarga dan ketebalan. Itu cukup untuk uji, tetapi rapuh. Aplikasi sebaiknya mendaftarkan berkas font yang sama lewat `add_fonts`. Di Windows dan macOS ini belum diuji.

### Jalur B: risiko dan penanganannya

- **Aksesibilitas.** `internal/backends/winit/accesskit.rs` hanya membuat simpul teks untuk `TextInput` bawaan, dan tidak ada API publik untuk menambah simpul sendiri. [SUMBER] Dibuktikan lewat AT-SPI: kanvas tidak punya antarmuka `Text`. `TextInput` tersembunyi yang mencerminkan paragraf aktif terbaca lengkap (345 karakter). [DIUJI] Cermin itu bisa jadi jalan keluar, tetapi sinkronisasi fokus dan kursornya belum diuji.
- **Bergantung pada fitur `unstable-*`.** `unstable-wgpu-30` dan `unstable-winit-030` tidak dilindungi jaminan stabilitas Slint. Cabang utamanya sudah pindah ke winit 0.31.
- **Mesin tanpa GPU.** Program berhenti saat mulai sampai `SLINT_WGPU_CPU=1` dipasang, dan Vello perlu batas wgpu bawaan, bukan `downlevel_webgl2`. [DIUJI]

### Jalur C: mengapa bukan saran utama

- **WordCraft** (MIT/Apache-2.0) paling dekat dengan tujuan aplikasi ini, dan crate mesinnya terpisah dari antarmuka. [SUMBER] Penilaian mereka sendiri per 14 Desember 2026: tahap alfa, 517 dari 529 fitur ribbon punya perintah, kedalaman fitur sekitar 71%, dan belum pernah dibandingkan dengan Word pada kumpulan berkas nyata. [KLAIM]
- Banyak dependensinya dipatok ke commit git di `storytold/craft-libs`, dan repositorinya berubah sangat cepat (2.742 isu dan 1.549 PR terbuka pada 14 Desember 2026).
- **rdocx dan ooxmlsdk-layout** sudah punya tata letak yang bisa dijalankan (§2.3), tetapi keduanya dibuat untuk mengubah berkas menjadi PDF, bukan untuk disunting ketikan demi ketikan. rdocx punya peta sumber dan pemakaian ulang mesin, jadi lebih dekat ke kebutuhan editor.
- Paling berguna sebagai rujukan dan sumber potongan kode dengan atribusi: tata letak persamaan, pencetakan, daftar kekurangan.
- **F-Office** (MIT) satu-satunya di sini yang tujuannya persis kebutuhan kita: pemisah halaman sama dengan Word, dan tata letaknya dibuat untuk disunting. API publiknya memuat `EditableLayoutEngine`, `IncrementalEditUpdate`, dan `PreparedDocument`. [SUMBER] Crate di dalamnya belum dijanjikan stabil sebelum 1.0.
- **WordCraft dan F-Office belum saya jalankan.** Pembangunan keduanya ditolak oleh sistem izin sesi ini, jadi kecocokan halamannya belum diketahui.

**Sebelum menulis mesin halaman sendiri, F-Office layak diuji dulu** dengan pasangan .docx dan PDF buatan Word yang disebut di `03-aturan-tata-letak-word.md`. Kumpulan 89 berkas di §2.3 terlalu mudah untuk membedakan mesin yang sudah baik. Bila F-Office jelas mengungguli LibreOffice di sana, memakai atau mencabangkannya bisa menghemat pekerjaan terbesar di proyek ini. Lisensi MIT-nya cocok dengan GPL-3.0.

## 2. Hasil pengujian

### 2.1 Kanvas, IME, dan pembaca layar

Isi uji sama untuk keduanya: satu halaman dengan paragraf rata kiri-kanan, campuran Latin, Arab, Jepang, dan Devanagari, seleksi, serta kursor. IME yang dipakai adalah `ibus-hangul`, dengan ketikan dari `xdotool`.

| Uji | GPUI 0.3.0 | Slint 1.19.1 |
|---|---|---|
| Halaman tampil benar | Lulus | Lulus |
| Susunan huruf IME | `ㅎ → 하 → 한`, lalu masuk `한` | Sama |
| Jalur IME | `EntityInputHandler` + `Window::handle_input` (API publik) | `WinitWindowAccessor::on_winit_window_event`, karena `FocusScope` menolak kejadian komposisi (`input_items.rs` ~676 dan ~732) |
| Pohon AT-SPI | `entry` "Halaman dokumen", antarmuka `Text`, 325 karakter, kursor di 325 | `entry` "Halaman dokumen" tanpa antarmuka `Text` |
| Blur latar | Tidak ada | `backdrop-blur` berfungsi di atas kanvas Vello |
| Tata letak satu paragraf 6 baris (parley) | 0,33–0,42 ms | 0,34–0,85 ms |
| rustc 1.97 | **Gagal**, perlu 1.100 | Lulus |

Batas uji ini: hanya X11, hanya IME Korea, dan pembaca layarnya diganti skrip AT-SPI, bukan Orca. Antarmuka `Text` GPUI baru dibaca, belum dicoba untuk memindah kursor.

Parley memilih Unifont untuk huruf Arab pada uji GPUI. Aplikasi perlu daftar font pengganti sendiri.

### 2.2 Simpan ulang .docx

Sebanyak 131 berkas `.docx` dari data uji Apache POI, 116 di antaranya terbaca oleh skrip pembanding. Tiap berkas dibuka, dipaksa ditulis ulang, lalu elemen dan atribut XML-nya dibandingkan.

| Crate | Tersimpan | Tanpa kehilangan | Butir XML hilang |
|---|---|---|---|
| **ooxmlsdk 0.16.0** | 114 dari 116 | **112** | **16** |
| rdocx 0.18.0 | 105 dari 116 | 93 | 973 |
| docx-rs 0.4.22 | 91 dari 116 | 1 | 158.628 |
| docx-rust 0.1.11 | 111 dari 116 | 1 | 657.762 |

Pada berkas buatan dengan elemen dari namespace tak dikenal:

- **rdocx** menyimpan semuanya.
- **ooxmlsdk** membuang elemen dan atribut tak dikenal di dalam paragraf bila bagian itu ditulis lewat struktur bertipe. Bagian yang tidak disentuh tetap sama persis byte demi byte.

Jadi ooxmlsdk perlu lapisan tambahan di aplikasi: simpan XML asli tiap paragraf, dan tulis ulang hanya paragraf yang berubah.

### 2.3 Jumlah halaman dibanding catatan Word

Sebanyak 89 berkas dari kumpulan yang sama menyimpan jumlah halaman yang dicatat Word di `app.xml`.

| Mesin | Sama, semua berkas | Sama, berkas multi-halaman | Waktu |
|---|---|---|---|
| LibreOffice (pembanding) | 82 dari 89 | 20 dari 21 | - |
| rdocx 0.18.0 | 80 dari 89 | 16 dari 21 | 1,5 detik untuk 53 halaman; 5,1 detik untuk 181 halaman |
| **ooxmlsdk-pdf 0.1.0** | **85 dari 89** | 19 dari 21 | 2,2 detik untuk 58 halaman; 5,9 detik untuk 177 halaman (termasuk menulis PDF) |

Untuk ooxmlsdk-pdf, tiga berkas berbeda jumlah halamannya dan satu gagal dibuka (`ExternalEntityInText.docx`).

**`ooxmlsdk-layout` layak dipakai sebagai pembanding otomatis di CI**, di samping LibreOffice: berbahasa Rust, tanpa program luar, dan hasilnya setara di kumpulan ini. Untuk editor ia belum cocok langsung: ia menata seluruh dokumen sekali jalan, dan saya tidak menemukan API penataan bertahap atau peta dari glif ke posisi sumber (dicari dengan grep, tidak dibaca seluruhnya). Crate ini baru terbit 21 Desember 2026, sekitar 754 ribu baris, dan hampir belum ada penggunanya. Lisensinya MIT/Apache ditambah IJG dan SunPro, yang meminta pernyataan atribusi.

Kumpulan ini kecil: 68 dari 89 berkas hanya satu halaman, dan catatan `Pages` bisa usang. Angka ini hanya saringan kasar; acuan yang lebih kuat ada di `03-aturan-tata-letak-word.md`. Pelajaran untuk mesin sendiri: menata ulang seluruh dokumen pada tiap ketikan terlalu lambat, jadi tata letak bertahap harus ada sejak awal.

### 2.4 Uji kecil lain

- **spellbook 0.4.2 + kamus id_ID**: termuat dalam 6,6 ms. `mempertanggungjawabkan`, `dituliskannya`, dan `rumah-rumah` benar. `perushaan` disarankan menjadi `perusahaan`. Kekurangan: `keberlanjutan` ditandai salah, jadi kamusnya perlu ditambah. Saran perlu 11–36 ms per kata, jadi jalankan di utas lain.
- **Loro 1.21.2**: huruf tebal, gabung dua salinan, dan undo yang tidak menghapus suntingan rekan semuanya benar. 100.000 sisipan satu huruf selesai dalam 26 ms.
- **ratex 0.1.16**: tiga rumus LaTeX (pecahan dengan akar, matriks, integral) tertata dalam 0,05–0,38 ms.
- **Lisensi dependensi**: pohon GPUI (sekitar 420 paket) dan Slint (sekitar 370 paket) tidak memuat lisensi yang bentrok dengan GPL-3.0. Dua paket di pohon GPUI berlisensi MPL-2.0 (`dwrote`, `option-ext`), dan itu boleh.
- `rdocx` 0.18.0 mematok `zune-jpeg =0.5.15`, sehingga tidak bisa satu program dengan `ooxmlsdk-pdf` 0.1.0.

## 3. Toolkit antarmuka

"Aktif" berarti ada commit pada Desember 2026.

| Toolkit | Versi, rilis | Lisensi | Status | Kanvas, IME, aksesibilitas, efek |
|---|---|---|---|---|
| **GPUI** | 0.3.0, 2026-12-09 | Apache-2.0 | Aktif | Lihat §2.1. Simpul AccessKit sendiri lewat `Element::a11y_synthetic_children` (`src/element.rs:133`). Bayangan, gradien, animasi ada. |
| gpui-kit / gpui-component | 1.1.0, 2026-12-21 | Apache-2.0 | Aktif | 75+ komponen: menu, dialog, dok, tabel, tab, bagan, toolbar. [SUMBER] |
| gpui-ce | 0.3.0, 2026-10-20 | Apache-2.0 | Aktif | Cabang komunitas GPUI; cadangan bila arah GPUI berubah. |
| **Slint** | 1.19.1, 2026-11-24 | GPL-3.0-only, bebas royalti 2.0, atau komersial | Aktif | Lihat §2.1. Kanvas: `Image::from_rgba8`, `Image::try_from(wgpu::Texture)`, `set_rendering_notifier`. `backdrop-blur` hanya di perender Skia dan FemtoVG. |
| egui / eframe | 0.38.1, 2026-12-15 | MIT/Apache | Aktif | IME dan AccessKit ada. Teks bawaan **belum mendukung bidi** (`epaint/src/text/text_layout.rs:1570`), jadi halaman perlu mesin teks sendiri. |
| iced | 0.14.0, 2025-12-07 | MIT | Aktif | IME ada, **tidak ada AccessKit**, termasuk di cabang utama. |
| Masonry / Xilem | 0.5.0, 2026-12-03 | Apache-2.0 | Aktif | Secara teknis cocok: `masonry_core` sudah memetakan tata letak parley ke simpul `TextRun`. Menyebut diri eksperimental dan penggunanya sedikit. |
| Floem | 0.2.0, 2024-11-14 | MIT | Commit aktif, dua tahun tanpa rilis | Cabang utama memakai winit beta dan AccessKit opsional. |
| Dioxus Native / Blitz | 0.7.10, 2026-07-30 / 0.2.1 (0.3 masih beta) | MIT/Apache | Aktif | Kejadian IME dan AccessKit ada, tanpa `contenteditable`. |
| Tauri | 2.13.1, 2026-12-12 | MIT/Apache | Aktif | Antarmuka memakai webview; di Linux WebKitGTK. Kanvas, IME, dan aksesibilitas harus dibuat dengan teknologi web, dan hasil gambar bisa berbeda antar-OS. |

Bebas royalti Slint tidak diperlukan di sini, karena pilihan GPL-3.0 sudah cocok. Syaratnya, bila suatu saat dipakai: tampilkan `AboutSlint` atau lencana, tidak untuk perangkat tertanam, dan tidak membuka API Slint.

winit 0.30 dan GPUI sama-sama memakai IMM32 untuk IME di Windows, bukan TSF. Perlu diuji di Windows, terutama untuk bahasa Jepang dan Tionghoa.

## 4. Teks

| Crate | Versi, rilis | Lisensi | Catatan |
|---|---|---|---|
| **parley** | 0.14.0, 2026-12-02 | Apache/MIT | Rata kiri-kanan, bidi, fitur OpenType, font variabel, kotak mengambang, lebar berbeda tiap baris. **Belum ada: pemenggalan kata, tab stop, teks vertikal.** Pemenggalan CJK/Thai perlu fitur `complex-scripts`. |
| fontique | 0.14.0, 2026-12-02 | Apache/MIT | Pencarian dan pengganti font. |
| cosmic-text | 0.19.0, 2026-04-22 | MIT/Apache | Rata kiri-kanan dan bidi ada; pembungkusan dengan indentasi belum. Kurang pas untuk tata letak halaman. |
| harfrust | 0.16.2, 2026-11-27 | MIT | Pembentuk glif. **rustybuzz (0.20.1, 2024-11) sudah dinyatakan usang** dan diganti ini. |
| skrifa / read-fonts | 0.50.0 / 0.47.0, 2026-11-10 | MIT/Apache | Dipakai Chromium dan Skia. |
| swash | 0.2.11, 2026-12-14 | Apache/MIT | Rasterisasi glif. |
| fontdb | 0.24.0, 2026-07-29 | MIT | Alternatif fontique yang lebih sederhana. |
| icu_segmenter (ICU4X) | 2.4.0, 2026-10-22 | Unicode-3.0 | Batas kata, baris, kalimat; termasuk Thai dan CJK. |
| hypher | 0.1.8, 2026-09-17 | MIT/Apache | Pemenggalan kata; **tidak ada bahasa Indonesia** [DIUJI]. |
| hyphenation | 0.8.4, 2021-08-19 | Apache/MIT | Ada bahasa Indonesia, tetapi polanya GPL-2.0 (lihat §0). Tidak aktif sejak Januari 2024. |

**Pemenggalan bahasa Indonesia** paling aman ditulis sendiri. Pola suku kata bahasa Indonesia cukup teratur untuk dibuat dari aturan (V-KV, VK-KV, dan awalan/akhiran), tanpa menyalin `hyph-id`.

## 5. Penggambaran

| Crate | Versi, rilis | Lisensi | Catatan |
|---|---|---|---|
| **vello_cpu** | 0.5.0, 2026-12-07 | Apache/MIT | Tanpa GPU, punya filter blur dan bayangan. Cocok untuk miniatur, WordArt, dan teks berputar di GPUI. |
| vello_gpu | 0.5.0, 2026-12-07 | Apache/MIT | Persiapan di CPU, raster di GPU. Memakai wgpu 30, jadi bisa mengganti Vello di jalur B. Belum diuji. |
| vello | 0.12.1, 2026-12-07 | Apache/MIT | Menyebut diri alfa; perlu compute shader; belum ada filter. Dipakai di uji Slint. |
| skia-safe | 0.159.0, 2026-12-13 | MIT | Paling lengkap, tetapi ikatan ke C++ dan unduhan biner besar saat dibangun. |
| tiny-skia | 0.12.0, 2026-02-02 | BSD-3 | Sederhana dan stabil, tanpa teks. |

## 6. Berkas

| Kebutuhan | Saran | Versi, lisensi | Catatan |
|---|---|---|---|
| .docx | **ooxmlsdk** | 0.16.0, 2026-12-10, MIT/Apache | Struktur bertipe dari skema OOXML. Lihat §2.2. |
| .docx, rujukan | rdocx | 0.18.0, 2026-12-16, MIT/Apache | Menyimpan XML tak dikenal, punya tata letak sendiri. Hampir semua commit dari satu orang. |
| XML dan ZIP | quick-xml, zip | 0.43.0 dan 9.10.1, Desember 2026, MIT | Aktif. |
| PDF keluar | **krilla** | 0.8.2, 2026-06-04, MIT/Apache | PDF bertanda (aksesibel), PDF/A-1 sampai 4, PDF/UA-1. Tidak ada enkripsi atau tanda tangan digital. Dipakai Typst. |
| PDF, tingkat rendah | pdf-writer | 0.16.0, 2026-12-14 | Dasar krilla. printpdf 0.14.0 (MIT dan BSD-3) adalah alternatif yang lebih sederhana. |
| PDF masuk | **hayro** | 0.10.0, 2026-12-07, Apache/MIT | Baca dan gambar saja. `lopdf` 0.48.0 untuk mengubah PDF, `pdfium-render` 0.9.8 bila perlu PDFium. |
| RTF | rtf-parser | 0.5.0, 2026-11-09, MIT | Baca dasar; gambar biner belum didukung. Penulisan RTF ditulis sendiri. |
| ODT | tidak ada crate matang | - | Tulis sendiri di atas quick-xml dan zip. rdocx bisa mengekspor ODT. |
| EPUB | epub-builder (tulis), rbook (baca) | 0.9.0 MPL-2.0; 0.7.13 Apache-2.0 | Crate `epub` 2.1.6 GPL-3.0-or-later juga boleh. |
| HTML / Markdown | html5ever, ammonia / comrak | 0.40.1, 4.2.7 / 1.4.0 | Untuk tempel dari web dan impor. |
| .doc lama | olecfsdk 0.1.0, atau rujukan `docbin` WordCraft | MIT/Apache | Sangat baru. |

## 7. Model dokumen, undo, dan penyuntingan bersama

| Crate | Versi, rilis | Lisensi | Catatan |
|---|---|---|---|
| **Loro** | 1.21.2, 2026-12-19 | MIT | Teks kaya dengan tanda, pohon yang bisa dipindah, daftar yang bisa dipindah, dan `UndoManager` yang memperhitungkan perubahan rekan. |
| yrs (Yjs) | 0.28.2, 2026-11-19 | MIT | Matang dan kompatibel dengan ekosistem Yjs. Dipakai BetterOffice untuk .docx. Tidak ada tipe pohon seperti `LoroTree`. |
| automerge | 0.13.0, 2026-12-18 | MIT | Tanda teks ada; saya tidak menemukan pengelola undo di sumbernya. |
| crop / ropey | 0.4.3 / 1.6.1 | MIT | Rope teks biasa, tanpa penggabungan. |

Untuk syarat "suntingan tercatat sebagai operasi yang bisa digabung sejak awal", sarannya:

- Semua perubahan lewat satu lapisan perintah aplikasi (misalnya `SisipTeks`, `UbahGaya`, `PindahBlok`). Antarmuka tidak pernah menyentuh Loro langsung.
- Paragraf, tabel, dan sel menjadi simpul `LoroTree` dengan ID tetap; teks memakai `LoroText`; format huruf memakai tanda.
- XML asli yang belum dipahami aplikasi disimpan menempel pada simpulnya, supaya .docx tetap utuh.
- Mesin tata letak membaca salinan ringkas dari model, bukan Loro langsung, supaya cepat dan bisa diganti.

Yang belum diuji: ukuran memori dan waktu muat Loro untuk dokumen ratusan halaman. Uji ini sebaiknya jadi langkah pertama pembangunan.

## 8. Ejaan dan tata bahasa

| Komponen | Versi, rilis | Lisensi | Catatan |
|---|---|---|---|
| **spellbook** | 0.4.2, 2026-06-03 | MPL-2.0 | Pembaca kamus Hunspell. Menyebut diri alfa. Lulus uji dengan id_ID. |
| **harper-core** | 3.2.0, 2026-11-13 | Apache-2.0 | Tata bahasa **khusus bahasa Inggris**. |
| zspell | 0.5.5, 2024-06-13 | Ditandai "non-standard" di crates.io | Tidak aktif sejak Juli 2024. |
| nlprule | 0.6.4, 2021-04-24 | MIT/Apache | Mati. |

Kamus:

- **Indonesia**: `id_ID` di LibreOffice/dictionaries, 46.905 entri, LGPL-3.0. Boleh dibawa oleh aplikasi GPL-3.0.
- **Tesaurus Indonesia**: `th_id_ID_v2`, LGPL-2.1, diturunkan dari data Pusat Bahasa 2008. Hak atas data asalnya sebaiknya diperiksa sebelum dibawa.
- **Inggris**: en_US, en_CA, en_AU dari SCOWL (longgar, dengan atribusi); en_GB LGPL.
- **Tata bahasa Indonesia**: tidak ditemukan pustaka Rust. Mulai dari aturan sederhana sendiri: `di` sebagai awalan atau kata depan, kata berulang, spasi, tanda baca.

## 9. Persamaan, bagan, gambar, dan cetak

- **Persamaan.** `ratex` 0.1.16 (MIT) menata LaTeX, tetapi modelnya LaTeX, bukan OMML milik Word. Tata letak matematika Typst 0.15.1 (Apache-2.0) dan `rdocx-layout/math.rs` layak dibaca. Yang perlu ditulis: penyunting OMML, tabel MATH dari font (lewat `read-fonts`), dan penerjemah LaTeX ke OMML.
- **Bagan.** `plotters` 0.3.7 (MIT, rilis terakhir 2024-09), `charts-rs` 2.8.1 (Apache-2.0), dan `charming` 0.7.0 menggambar bagan umum, bukan bagan DrawingML. Bagan Word yang bisa disunting perlu perender sendiri.
- **SVG.** `usvg`/`resvg` 0.51.0 (Apache/MIT): SVG statis, tanpa animasi.
- **Gambar.** `image` 0.25.10 mencakup PNG, JPEG, GIF, TIFF, BMP, WebP. `emf-core`/`wmf-core` (MIT) untuk gambar lama Office; baru dan belum diuji.
- **Cetak.** Tidak ada satu crate untuk semua OS. Linux: buat PDF dengan krilla lalu kirim ke CUPS (`cups_rs` 0.3.0 MIT, atau portal cetak lewat `ashpd` 0.14.3). macOS: CUPS atau `NSPrintOperation` lewat `objc2-app-kit`. Windows: `winprint` 0.4.2 (BSD-3). `craft-print` dari WordCraft memakai pola yang sama, yaitu PDF ke antrean sistem, dan bisa dijadikan contoh. [SUMBER]

## 10. Pengolah kata Rust yang sudah ada

| Proyek | Lisensi | Isi | Yang bisa dipelajari |
|---|---|---|---|
| WordCraft | MIT/Apache-2.0 | Aplikasi lengkap di atas egui, sekitar 466 ribu baris | `docs/gaps.md` dan `docs/target-app-parity.md` adalah daftar kekurangan nyata terhadap Word. Kesenjangan nomor 1 mereka: tidak pernah menguji berkas nyata. |
| F-Office 0.13.2 | MIT | Mesin tata letak dan penyuntingan .docx, editor untuk macOS/Linux | Tujuannya pemisah halaman yang sama dengan Word; membawa font bermetrik sama; punya penataan bertahap. Perlu Rust 1.100. |
| BetterOffice | Apache-2.0 | Mesin DOCX/XLSX/PPTX dengan yrs, antarmuka React | Cara memetakan .docx ke CRDT. |
| rdocx | MIT/Apache-2.0 | Pustaka .docx dan tata letak | Peta dari glif kembali ke posisi sumber, berguna untuk klik dan kursor. |
| GenOffice | Apache-2.0 (folder `ee` belum diperiksa) | Aplikasi TypeScript, bukan Rust | Tidak relevan untuk mesin. |
| ElyOffice | AGPL-3.0 | GPUI + LibreOfficeKit | Jangan menyalin kodenya. |

Crate `wordcraft` 0.1.2 di crates.io adalah paket lain yang tidak berhubungan dengan proyek WordCraft.

## 11. Yang harus ditulis sendiri pada jalur A dan B

1. Mesin halaman menurut aturan Word: bagian, kolom, janda/yatim, jaga dengan berikutnya, tabel lintas halaman, catatan kaki, objek mengambang, kop dan kaki halaman.
2. Tab stop, pemenggalan kata, dan jarak baris menurut Word di atas parley.
3. Penataan bertahap, supaya ketikan di dokumen panjang tetap lancar.
4. Model dokumen di atas Loro, dan peta dua arah ke OOXML yang menjaga XML asli.
5. Kursor, seleksi, dan klik lintas halaman, tabel, dan catatan kaki.
6. Ribbon. gpui-kit menyediakan tombol, menu, dan tab, bukan ribbon.
7. Lacak perubahan, komentar, bidang, daftar isi, rujukan silang, dan sitasi.
8. Penyunting persamaan OMML dan perender bagan DrawingML.
9. Pemenggalan dan aturan tata bahasa Indonesia.
10. Dialog cetak tiap OS dan pohon aksesibilitas dokumen (judul, tabel, daftar).

## 12. Program uji yang layak disalin

Semua ada di folder sementara dan akan hilang bersama mesin ini:
`tools/riset-teknologi/` (path di dalam skrip masih menunjuk ke folder kerja sementara)

| Folder atau berkas | Guna |
|---|---|
| `gpui-canvas/` | Titik mulai jalur A: elemen halaman sendiri, glif parley lewat `paint_glyph`, IME, dan simpul AccessKit. Bangun dengan `cargo +1.100.0`. |
| `slint-canvas/` | Titik mulai jalur B: Vello di wgpu milik Slint, IME lewat winit, `backdrop-blur`, cermin `TextInput`. |
| `uji_ime.sh`, `uji_a11y.sh`, `pohon_a11y.py` | Uji IME dan pohon AT-SPI tanpa layar; cocok untuk CI Linux. |
| `docx-rt/`, `bandingkan.py`, `buat_docx2.py` | Uji simpan ulang .docx. |
| `halaman.py`, `hal-rdocx/`, `hal-ooxml/` | Perbandingan jumlah halaman dengan catatan Word. |
| `kecil/` | Contoh spellbook, Loro, dan ratex. |

Kode uji ini ditulis padat dan hanya untuk pembuktian. Salin polanya, bukan gayanya.

## 13. Yang belum diuji

- Windows, macOS, Wayland, dan GPU sungguhan.
- IME selain Korea; pembaca layar nyata seperti Orca, NVDA, dan VoiceOver.
- WordCraft dan F-Office (ditolak sistem izin).
- krilla, hayro, vello_gpu, winprint, dan CUPS hanya dibaca.
- Kinerja GPUI dan Loro pada dokumen ratusan halaman.
