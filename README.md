# Write

An open-source word processor in Rust that opens and saves `.docx` natively, keeps the
ribbon people already know, and shows the parts of a document that are usually hidden.

![Write with the list of styles open over a page, and the pages of each section on the left](docs/gambar/tahap-4-format.png)

> **Status: early.** Write opens, shows, edits, formats and saves `.docx` files, and keeps what it does not know yet. Pictures, tables and page setup come next.

Try it (Linux, with [Rust](https://rustup.rs) and the headers of `fontconfig`, `libxkbcommon`, `libxkbcommon-x11` and `libxcb`):

```bash
cargo run --release -p write-app -- samples/coastal-restoration-handbook.docx
```

- Decisions so far: [docs/keputusan.md](docs/keputusan.md) (Indonesian)
- First milestone: [docs/gelombang-1.md](docs/gelombang-1.md) (Indonesian)
- Research: [docs/riset](docs/riset) (Indonesian)

## Licence

[GPL-3.0-or-later](LICENSE). Write is not affiliated with Microsoft. It uses
[Phosphor Icons](https://phosphoricons.com) (MIT) and fonts under the SIL Open Font License.
