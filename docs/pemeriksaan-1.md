# Pemeriksaan besar 1

Dilakukan setelah tahap 5b dan penerapan maket D. Kode diperiksa lima pemeriksa terpisah: arsitektur, kasus tepi, penanganan galat, keamanan, dan pengujian. Antarmuka diperiksa dari tujuh sisi: aksesibilitas, tata letak, tulisan, tipografi, warna, polesan, dan gerak. Semua temuan berat dan sedang diperbaiki kecuali yang tercatat di bagian "Belum".

## Yang diperbaiki

### Dokumen bisa rusak atau hilang

| Temuan | Sekarang |
| --- | --- |
| *Replace* atas seluruh isi tautan menghapus tautannya dan menaruh teks di tempat lain | Teks baru masuk ke dalam tautan. Hal yang sama untuk teks yang dilacak dan field |
| *Replace* menghapus catatan kaki, komentar, dan gambar di antara huruf yang cocok | Hanya hurufnya yang diganti |
| Teks yang diketik saat berkas lain sedang dibuka ikut hilang | Selama pembukaan, dokumen lama tidak menerima apa pun |
| Salinan pemulihan terhapus saat aplikasi berhenti mendadak | Salinan hanya dihapus bila dokumen tersimpan atau pengguna memilih *Don’t Save* |
| Salinan gagal dibuat tanpa kabar | Pengguna diberi tahu sekali, beserta sebabnya |
| Tanpa desktop portal, dokumen tidak bisa disimpan sama sekali | Aplikasi menawarkan nama dan folder yang bebas |
| Menyimpan mengganti pemilik, grup, dan tautan keras berkas | Semuanya dipertahankan |
| Program lain mengubah berkas ketika dokumen panjang sedang ditulis | Versi berkas diperiksa sekali lagi tepat sebelum diganti |

### Aplikasi berhenti atau macet

- Mengetik setelah mengeklik kotak yang masih kosong, dan nama style berawalan huruf non-ASCII, dulu menghentikan aplikasi.
- Berkas yang sengaja dibuat jahat tidak lagi menghabiskan memori atau waktu: miliaran kolom, rantai style tanpa akhir, nomor daftar raksasa, tabel dan gambar bersarang, dan gambar yang mengaku berukuran satu juta piksel. Ada dua belas uji untuk ini, masing-masing selesai di bawah satu detik.
- Satu berkas yang menggagalkan pembacaan hanya menggagalkan berkas itu, bukan jendela lain yang terbuka.

### Kabar yang jelas

- Pesan galat menyebut langkah berikutnya. Berkas `.doc` lama, berkas bersandi, berkas rusak, dan berkas hanya-baca punya pesan masing-masing.
- Bagian yang rusak di dalam dokumen (style, daftar, header) disebutkan saat dokumen dibuka.
- `log.txt` di `~/.local/state/write-app` mencatat kejadian penting. Isi dan nama dokumen tidak ikut tercatat. `write-app --version` dan `--help` berfungsi tanpa layar.

### Kecepatan

Diukur pada dokumen 521 halaman.

| Perintah | Sebelum | Sesudah |
| --- | --- | --- |
| Style baru untuk satu paragraf | 570 ms | 35 ms |
| Mengubah sebuah style | 569 ms | 16 ms |
| Nomor halaman | 698 ms | 121 ms |
| Daftar baru di awal dokumen | 912 ms | 325 ms |

Janji "di bawah 50 ms per ketukan pada 200 halaman" sekarang diuji di setiap perubahan. Hasil saat ini 10,5 ms pada 248 halaman.

### Antarmuka

Ribbon bisa digulir di jendela sempit, fokus papan ketik selalu terlihat, setiap bagian jendela terjangkau dengan `F6`, dan salinan yang tertinggal tidak dibuang tanpa bertanya.

## Hasil ukur setelah perbaikan

| Ukuran | Hasil |
| --- | --- |
| Simpan ulang berkas nyata | 10.453 dari 10.453 berkas Word yang utuh, tanpa kehilangan |
| Berkas yang memang rusak, ditolak dengan pesan | 31, daftarnya di [riset/berkas-rusak.txt](riset/berkas-rusak.txt) |
| Suntingan acak | 24.000 rangkaian, tanpa beda antara tata letak bertahap dan dari awal |
| Jumlah halaman sama dengan acuan | 95,5% dari 1.375 berkas (berkas uji 98,3%, dokumen nyata 83,7%) |

Untuk mengulang uji simpan:

```bash
cargo run --release --example roundtrip -p write-doc -- <folder> 1 docs/riset/berkas-rusak.txt
```

## Belum

| Temuan | Berat | Dikerjakan di |
| --- | --- | --- |
| Aturan menggambar dokumen masih di lapisan jendela, padahal ekspor PDF membutuhkannya | Sedang | Tahap 6 |
| Empat tempat membaca field Word dengan cara masing-masing | Sedang | Sebelum sitasi |
| Skala teks dari pengaturan desktop belum diikuti | Sedang | Tahap 7 |
| Label 11 px, dan judul dialog yang panjang terpotong | Rendah | Gelombang 2 |
| Di tabel satu kolom, *Backspace* sesudah *Select Row* mengosongkan sel, bukan menghapus barisnya | Rendah | Belum dijadwalkan |
| Tabel 999 baris × 63 kolom masih lambat: 0,4 detik per ketikan, 14 detik untuk membatalkan penghapusannya | Rendah | Belum dijadwalkan |

Sudah dikerjakan sesudah pemeriksaan ini, bersama navigasi Alt:

- Setiap tombol ribbon, setiap pilihan di daftarnya, dan panah kecil di kotak angka ditekan oleh `crates/write-app/tests/ribbon.rs`, lalu hasilnya dicari di berkas `.docx`. Tombol baru yang belum tercantum di sana membuat ujinya gagal.
- Semua tab ribbon bersama-sama menjadi satu perhentian `Tab`; panah berpindah di antaranya, dan panah di dalam ribbon tidak keluar darinya.

Sudah dikerjakan di 5c, bersama fitur tabel:

- Sel yang terpilih kini berarti sama bagi salin, potong, hapus, ketik, dan format. Bila pilihan masuk ke tabel dari teks di luarnya, yang terpilih adalah baris utuh.
- Klik di dekat batas baris memilih sel yang ditunjuk.
- Tabel 999 baris × 8 kolom menerima ketikan dalam 17–22 ms.
- Dua pemeriksa terpisah membaca kode tabel sebelum disimpan. Yang terberat: menghapus kolom di bawah baris judul yang digabung menghapus seluruh tabel, dan menempel baris di samping sel gabungan menghapus isi sel itu. Keduanya diperbaiki, lalu 6.000 tabel acak yang sah diubah enam kali berturut-turut tanpa kesalahan.

Cacat lama yang ditemukan sambil mengerjakannya, semuanya kini dijaga uji:

- Panah bawah macet di atas baris yang diawali tautan atau nomor halaman. Yang tidak tampak di antara dua baris kini milik baris berikutnya.
- Kursor di header memakai susunan baris halaman pertama, padahal nomor halaman bisa membuat header lebih panjang di halaman lain.
- Mengetik `4` sebagai ukuran huruf menghasilkan 48, karena kotaknya melengkapi angka.
- Kursor bisa diletakkan di garis pemisah catatan kaki.

## Matriks risiko

Diurutkan dari dampak kali kemungkinan. Yang sudah diperbaiki tetap dicantumkan karena ujinya menjaga agar tidak kembali.

| Kejadian | Kemungkinan | Dampak | Status |
| --- | --- | --- | --- |
| *Replace All* merusak tautan di dokumen panjang tanpa terlihat | Tinggi | Tinggi | Diperbaiki, diuji acak |
| Catatan kaki terhapus oleh *Replace* | Sedang | Tinggi | Diperbaiki |
| Aplikasi berhenti saat mengetik di kotak kosong | Tinggi | Sedang | Diperbaiki |
| Pemotongan lintas sel menyalin tetapi tidak menghapus | Sedang | Sedang | Diperbaiki |
| Salinan pemulihan hilang saat desktop berhenti | Rendah | Tinggi | Diperbaiki |
| Tidak ada portal berkas | Sedang | Tinggi | Diperbaiki |
| Program lain menulis berkas yang sama | Rendah | Tinggi | Diperbaiki |
| Berkas jahat menghabiskan memori | Rendah | Sedang | Diperbaiki |
| Dua puluh detik terakhir hilang saat listrik padam | Rendah | Rendah | Diterima |

## Putusan

Fondasinya sehat: membaca dan menulis `.docx` terbukti tanpa kehilangan, dan tata letak bertahap terbukti sama dengan tata letak dari awal. Bahaya terbesar ada pada penggantian teks, karena kerusakannya tidak terlihat di layar. Itu sekarang dijaga uji acak. Bahaya berikutnya adalah tabel, dan itu sudah ditangani di 5c.
