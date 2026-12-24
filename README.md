# Write

An open-source word processor in Rust that opens and saves `.docx` natively, keeps the
ribbon people already know, and shows the parts of a document that are usually hidden.

![A page with a selected picture in Write, and the pages of each section on the left](docs/gambar/tahap-5-tampilan.png)

> **Status: early.** Write opens, shows, edits, formats and saves `.docx` files, and keeps what it does not know yet. Pictures, tables, sections and PDF export work too.

Try it (Linux, with [Rust](https://rustup.rs) and the headers of `fontconfig`, `libxkbcommon`, `libxkbcommon-x11` and `libxcb`):

```bash
cargo run --release -p write-app -- samples/coastal-restoration-handbook.docx
```

- Decisions so far: [docs/keputusan.md](docs/keputusan.md) (Indonesian)
- First milestone: [docs/gelombang-1.md](docs/gelombang-1.md), and [how it did](docs/hasil-gelombang-1.md) (Indonesian)
- Research: [docs/riset](docs/riset) (Indonesian)

## Licence

[GPL-3.0-or-later](LICENSE). Write is not affiliated with Microsoft. It uses
[Phosphor Icons](https://phosphoricons.com) (MIT), fonts under the SIL Open Font License, the definitions of
shapes in [Apache POI](https://poi.apache.org) (Apache-2.0) and the table of symbols in
[dingbat-to-unicode](https://github.com/mwilliamson/dingbat-to-unicode) (BSD-2-Clause). Their licences are next to
the files in `assets`.
