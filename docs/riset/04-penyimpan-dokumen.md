# Penyimpan dokumen: hasil uji

Isi dokumen disimpan di Loro (CRDT), satu simpul per paragraf. Berkas ini mencatat apa yang diuji
sebelum itu diputuskan, dan satu kelemahan Loro yang harus dihindari.

## Beban (`tools/uji-loro`)

| | 200 halaman (2.400 paragraf) | 1.000 halaman (12.000 paragraf) |
|---|---|---|
| Membangun | 34 ms | 187 ms |
| Tambahan memori | 30 MB | 143 MB |
| Satu ketikan (median) | 2,7 µs | 2,75 µs |
| Membaca semua paragraf | 12 ms | 64 ms |

Teks ujinya berulang, jadi ukuran berkas snapshot Loro tidak bisa dijadikan patokan.

## Undo bawaan Loro tidak dipakai

`UndoManager` kehilangan format saat huruf yang dihapus dikembalikan. Kasus terkecilnya ada di
`tools/uji-loro/src/bin/undo_marks.rs`. Mematikan pelebaran tanda menyembuhkan kasus itu, tetapi uji
acak masih menemukan kasus lain ketika hapus dan format bertumpuk.

Write menyimpan sendiri potongan dokumen sebelum dan sesudah tiap langkah, lalu mengembalikannya
persis. Id paragraf (`NodeId`) milik Write, bukan milik Loro, sehingga tetap sama setelah undo.

## Simpan tanpa kehilangan

`cargo run --release --example roundtrip -p write-doc -- <folder>` membuka setiap `.docx`,
menyimpannya, lalu membandingkan isinya. Dijalankan pada 10.573 berkas dari repositori terbuka:

- 10.448 utuh. Simpan biasa: tiap bagian sama byte demi byte. Simpan ulang penuh: isi sama.
- 105 bukan dokumen Word: terenkripsi, zip rusak, berkas ODF berekstensi `.docx`, atau kasus uji
  buatan tanpa `w:document`. Semuanya diperiksa.
- 15 rusak dan ditolak dengan pesan: checksum salah, XML terpotong, sarang lebih dari 400 tingkat.
- 5 berisi XML tidak sah buatan tangan, misalnya dua `w:tblPr`. Urutannya berubah bila tabelnya
  ditulis ulang.
