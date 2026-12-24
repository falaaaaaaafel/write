# Pemeriksaan 2: ekspor PDF, lapisan struktur, gambar, pergantian halaman, dan paket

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

## Gambar, bentuk, dan simbol

Dua pemeriksa membaca pekerjaan ini, satu untuk aturan kode dan satu untuk kecocokannya dengan Word. Aturan yang diukur dari PDF buatan Word tercatat sebagai FL-16 sampai FL-20 dan GB-01 sampai GB-08 di [riset tata letak](riset/03-aturan-tata-letak-word.md).

| Temuan | Sekarang |
| --- | --- |
| Potongan gambar dengan angka yang mustahil menutup aplikasi saat ekspor PDF | Angka seperti itu diabaikan, dan satu kesalahan saat ekspor tidak lagi menutup aplikasi |
| Kotak teks yang tidak melipat baris tetap dilipat | Satu baris per paragraf, dan kotaknya selebar baris terpanjang |
| Kotak sebaris dan kotak di dalam grup memakai tinggi yang tersimpan | Setinggi isinya, seperti di Word |
| Garis dan poligon dari dokumen lama tidak tampil | Digambar melalui titik-titiknya |
| Bentuk lama yang digeser gagangnya tampil dalam bentuk bawaan | Rumus bentuknya dihitung |
| Grup yang diputar hanya memutar tempatnya | Isinya ikut berputar |
| Hanya belasan nama warna yang dikenal | Semua nama warna web dan warna sistem |
| Garis tembus pandang tampil pekat | Tembus pandang di layar dan di PDF |
| Bentuk tanpa garis yang bisa dibaca tampil sebagai kotak | Tidak tampil |
| Memilih gambar siap pakai memeriksa seluruh simpanan, dan yang gagal tidak pernah dibuang | Dicari langsung, dan yang gagal ikut dibuang |
| Halaman kecil di panel kiri menggambar isi yang seharusnya terpotong | Dipotong seperti di halaman besar |

## Pergantian halaman

Dua pemeriksa membaca pekerjaan ini. Yang kedua menata sekitar 7.000 dokumen acak dan mencari teks yang hilang, muncul dua kali, atau keluar dari kertas. Angka kecocokannya ada di [hasil gelombang 1](hasil-gelombang-1.md); aturannya tercatat di [riset tata letak](riset/03-aturan-tata-letak-word.md).

| Temuan | Sekarang |
| --- | --- |
| Catatan kaki yang dirujuk dari baris tabel yang memenuhi halaman tidak tampil | Baris itu terbelah supaya catatannya mendapat tempat |
| Catatan kaki dari baris yang terbelah tampil di halaman yang salah | Di halaman yang memuat rujukannya |
| Catatan kaki menimpa teks di kolom lain | Semua kolom ikut memendek |
| Sel gabungan yang melewati halaman keluar dari kertas | Berlanjut di halaman berikut, juga di dalam tabel bersarang |
| Baris judul tabel yang lebih tinggi dari halaman keluar dari kertas | Terbelah, dan tidak diulang |
| Teks di sel setinggi tetap menimpa baris di bawahnya | Terpotong, seperti di Word |
| Paragraf yang tertutup gambarnya sendiri tampil di luar kertas | Berlanjut di halaman berikut |
| Gambar yang mendorong paragrafnya keluar kolom tertinggal di kolom lama | Pindah bersama paragrafnya |
| Judul tertinggal sendirian bila paragraf sesudahnya didorong gambar | Ikut pindah |
| Rantai judul yang lebih panjang dari satu halaman terputus di sembarang tempat | Setiap judul tetap bersama paragraf sesudahnya |
| Paragraf terakhir di sel mengabaikan jarak sesudahnya | Dihitung, seperti di Word |

## Paket Linux

`packaging/linux/try.sh` memasang paketnya di Ubuntu yang kosong, membuka dokumen contoh, mengetik, menyimpan, memeriksa gambar jendela dan isi berkasnya, lalu mencopotnya. `.deb` dan arsipnya lolos di Ubuntu 24.04, dan di 22.04 lewat OpenGL; paket Arch lolos di Ubuntu 24.04 dengan `makepkg` dan `pacman`, tetapi belum dicoba di Arch sungguhan.

| Temuan | Sekarang |
| --- | --- |
| Di Ubuntu 22.04 tanpa kartu grafis jendelanya hitam, dan ujinya tetap lolos | Ujinya gagal bila jendela gelap. Penyebabnya GPUI 0.3.0 bersama Vulkan perangkat lunak Mesa 23.2: jendela kosong 30 baris pun hitam. Jalan keluarnya ada di README |
| Pemasang mengganti `~/.local/share` bila itu tautan, dan mengubah izin folder yang sudah ada | Berkas dipasang satu per satu; folder yang ada tidak disentuh |
| `sh install.sh` yang kedua gagal, begitu pula `PREFIX` yang relatif atau berisi `&` dan `\|` | Bisa diulang; `PREFIX` yang relatif berfungsi, yang tidak mungkin ditolak sebelum menulis apa pun. Diuji di `test-install.sh` |
| Program memuat alamat folder tempat ia dibuat | Tidak lagi, dan `package.sh` berhenti bila itu terjadi |
| Lisensi beberapa pustaka terlewat, dan dua versi pustaka yang sama tertukar | Dicari sampai ke subfolder, per versi |
| `.deb` tidak menyertakan bagian portal yang menampilkan dialog berkas | Disarankan kepada `apt` |

## Belum

- Ukuran huruf yang diatur di desktop belum diikuti. Skala layar sudah.
- Paket hanya dicoba tanpa kartu grafis sungguhan, dan baru dibuat untuk x86_64. Di glibc sebelum 2.39, membuka aplikasi dari terminal memunculkan satu baris peringatan yang tidak berpengaruh.
- Teks header tidak melipat di samping bingkai atau tabel mengambang di header, dan teks isi tidak turun di bawah bingkai header yang tinggi.
- Tinggi garis pemisah catatan kaki memakai satu nilai tetap. Paragraf dengan catatan kaki tidak ikut dibelah untuk menjaga judul bersama isinya.
- Sekelompok sel gabungan yang lebih tinggi dari satu halaman, di dalam tabel bersarang, terbelah tanpa menyambung isinya.
- Teks tegak, rumus, `altChunk`, dan huruf Asia Timur, Arab, dan Thaana belum ditata seperti di Word. Di sinilah sebagian besar selisih halaman yang tersisa.
- Pengecualian format per baris tabel (`tblPrEx`) hanya dibaca untuk garis tepi dan jarak dalam sel, belum untuk arsiran, perataan, dan indentasi.

- Arsiran digambar sebagai satu warna campuran. Efek teks yang melengkung, bayangan, pantulan, garis ganda, dan foto CMYK bernada belum ditiru.
- Kotak teks yang isinya menyambung ke kotak lain hanya tampil di kotak pertama. Teks di bentuk yang diputar tetap tegak.
- Geseran, cermin, dan perataan ubin gambar diabaikan. Gradasi grup dimulai ulang di setiap anggotanya.
- Kurva dan busur dari dokumen lama tampil sebagai tempat kosong bernama, begitu pula EMF, WMF, SmartArt, dan grafik.
- Gambar yang diletakkan langsung di paragraf, di luar potongan teks, tidak tampil. Gambar setelah page break di ujung paragraf tetap di halaman lama.
- Tidak ada kabar bila isian gambar menunjuk berkas di luar dokumen, atau bila huruf watermark tidak ada di font mana pun.
- Dokumen buatan yang ekstrem masih lambat diekspor: 1.000 bentuk sebesar halaman dengan ubin 1% butuh 45 detik, 8.000 gradasi bingkai yang berbeda 46 detik.
- Di halaman yang ditulis dari kanan ke kiri, tanda pemisah tetap di kanan sedangkan garisnya di kiri.
