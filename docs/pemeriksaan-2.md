# Pemeriksaan 2: ekspor PDF dan lapisan struktur

Dilakukan setelah tahap 6. Dua pemeriksa terpisah membaca ekspor PDF, satu untuk aturan kode dan satu untuk janji fiturnya; satu pemeriksa menjalankan lapisan struktur dengan dokumen buatan sendiri. Setiap perbaikan diawali uji yang gagal di kode lama.

## Ekspor PDF

| Temuan | Sekarang |
| --- | --- |
| Catatan kaki yang merujuk dirinya sendiri menghentikan aplikasi | Dibaca satu kali |
| PNG yang mengaku berukuran raksasa menghabiskan memori | Ditinggalkan, dan pengguna diberi tahu |
| Paragraf dengan puluhan ribu tautan memakan waktu kuadratik | 20.000 tautan di bawah satu detik pada versi teroptimasi |
| Teks butir daftar terbaca sebagai nomornya saja bila sesudah nomor hanya ada spasi | Nomor dan teks terbaca terpisah |
| Baris campuran kiri-ke-kanan dan kanan-ke-kiri terbaca terbalik | Terbaca menurut urutan aslinya |
| Tab dan ganti baris menyambung dua kata | Kata tetap terpisah saat disalin atau dicari |
| Teks tersembunyi bocor ke bookmark dan judul | Tidak ikut |
| Dua kotak teks dengan isi sama hanya dibaca satu | Keduanya dibaca |
| Tautan di header dan kotak teks tidak menuju tempatnya | Menurut bagian tempat tautan itu berada |
| Sel di baris yang tidak penuh jatuh di bawah judul kolom yang salah | Kolom yang kosong ikut ditulis |
| Font yang tidak boleh disematkan digambar tanpa teks yang bisa dicari, dan tanpa kabar | Teksnya ditulis di samping gambar hurufnya, dan pengguna diberi tahu |
| Jendela yang sedang ditutup menelan kabar tentang bagian yang tidak ikut | Jendela tetap terbuka bila ada yang perlu disampaikan |

Diuji ulang dengan 10.427 dokumen: semuanya berhasil diekspor. Yang tidak memenuhi PDF/A disebutkan kepada pengguna.

## Lapisan struktur

| Temuan | Sekarang |
| --- | --- |
| Dari beberapa tanda yang bunyinya sama, pembaca layar hanya mendapat satu | Semuanya terbaca |
| Warna section salah tempat di halaman yang rata tengah atau rata bawah | Ikut pindah bersama teksnya |
| Ribuan section atau gambar di satu halaman membekukan jendela 3 sampai 5 detik | Sekitar 0,2 detik per guliran |
| Section yang semua isinya di dalam bingkai tidak terlihat | Punya warna, nama, dan pemisah |
| Section di kolom berikutnya mewarnai seluruh lebar halaman | Hanya kolomnya sendiri |
| Tanda pemisah menyebut pengaturannya, padahal yang terjadi lain | Menyebut yang benar-benar terjadi |
| Tanda menutupi huruf di jendela kecil | Tanda tidak pernah di atas teks; selalu ada keterangan saat ditunjuk |
| Tanda yang berdesakan bergeser jauh dari tempatnya | Bergeser paling jauh satu tanda; selebihnya digabung dengan jumlahnya |
| *Starts a new page* muncul lagi di tengah paragraf panjang | Hanya di awal paragraf |
| Dua section yang memakai header yang sama tampak punya header masing-masing | Yang kedua tampak mengikuti yang pertama |
| Garis pemisah mencoret teks yang rata kanan atau ditulis dari kanan | Garis mulai dari sisi teks yang kosong |

## Belum

- Gambar yang dipudarkan (`a:lum`, `a:alphaModFix`), gradasi, dan isian gambar pada bentuk masih digambar polos. Ini dikerjakan di tahap 7.
- Di halaman yang ditulis dari kanan ke kiri, tanda pemisah tetap di kanan sedangkan garisnya di kiri.
