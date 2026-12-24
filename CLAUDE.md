# Write

Pengolah kata untuk dokumen panjang, format asli `.docx`. Rust + GPUI.

- Keputusan produk: `docs/keputusan.md`. Yang sedang dibangun: `docs/gelombang-1.md`.
- Aturan tata letak Word dan ukuran kecocokan: `docs/riset/03-aturan-tata-letak-word.md`.
- Tampilan: maket D di `docs/desain/maket-ios/`, alasannya di `docs/keputusan.md`.

Antarmuka, kode dan komentar berbahasa Inggris; dokumen di `docs/` berbahasa Indonesia.
Tombol yang belum berfungsi tidak ditampilkan. Fitur dianggap ada hanya bila ada ujinya.

## Uji

```bash
cargo fmt --all --check && cargo clippy --workspace --all-targets && cargo test --workspace
```

Perubahan pada baca/tulis `.docx` juga diuji terhadap folder berkas nyata:

```bash
cargo run --release --example roundtrip -p write-doc -- <folder berisi .docx>
```
