# Write

An open-source word processor in Rust that opens and saves `.docx` natively, keeps the
ribbon people already know, and shows the parts of a document that are usually hidden.

![A chapter of a handbook in Write, with the References tab open and the headings with their numbers on the left](docs/gambar/gelombang-2-tampilan.png)

> **Status: early.** Write opens, shows, edits, formats and saves `.docx` files, and keeps what it does not know yet. Pictures, tables, sections, chapter numbers, captions, cross-references, footnotes, tables of contents, indexes, citations, spelling (Indonesian and English) and PDF export work too.

On 436 documents that were set aside for this measurement, Write 0.2.0 has as many pages as Word on 93.6%, and LibreOffice
on 88.8%. [How that was measured](docs/hasil-gelombang-2.md) (Indonesian).

Citations are kept as [Zotero](https://www.zotero.org) keeps them in Word. Write works with a Zotero that is open on the
same computer, and without one it has its own sources, from BibTeX, RIS and CSL-JSON files or typed in. It goes on the
internet for one thing only: to ask doi.org about a DOI, when you press “Look Up”.

Try it (Linux, with [Rust](https://rustup.rs) and the headers of `fontconfig`, `libxkbcommon`, `libxkbcommon-x11` and `libxcb`):

```bash
cargo run --release -p write-app -- samples/coastal-restoration-handbook.docx
```

## Installing

`packaging/linux/package.sh` makes packages in `target/packages`, in about ten minutes. They need glibc 2.35 or later
(Ubuntu 22.04, Debian 12, Fedora 36) and a graphics driver with Vulkan or OpenGL. On a computer
without a graphics card, such as a virtual machine, the window stays black with Mesa 23.2 (Ubuntu 22.04). Start it as
`VK_ICD_FILENAMES=/none write-app` there.

On Arch and what comes from it, such as CachyOS:

```bash
cd target/packages && makepkg -sif
```

On Debian, Ubuntu and what comes from them:

```bash
sudo apt install ./target/packages/write-app_*.deb
```

Anywhere else, for one user, without `sudo`. `install.sh --remove` takes it away again:

```bash
tar xf target/packages/write-app-0.2.0-linux-x86_64.tar.gz && ./write-app-0.2.0-linux-x86_64/install.sh
```

`packaging/linux/try.sh` tries all of them in a clean Ubuntu, with Docker.

## More

- Decisions so far: [docs/keputusan.md](docs/keputusan.md) (Indonesian)
- Third milestone, right-to-left text, under way: [docs/gelombang-3.md](docs/gelombang-3.md) (Indonesian)
- Second milestone, long documents, done: [docs/gelombang-2.md](docs/gelombang-2.md), and [how it did](docs/hasil-gelombang-2.md) (Indonesian)
- First milestone, done: [docs/gelombang-1.md](docs/gelombang-1.md), and [how it did](docs/hasil-gelombang-1.md) (Indonesian)
- Research: [docs/riset](docs/riset) (Indonesian)

## Licence

[GPL-3.0-or-later](LICENSE). Write is not affiliated with Microsoft. It uses
[Phosphor Icons](https://phosphoricons.com) (MIT), fonts under the SIL Open Font License, the definitions of
shapes in [Apache POI](https://poi.apache.org) (Apache-2.0) and the table of symbols in
[dingbat-to-unicode](https://github.com/mwilliamson/dingbat-to-unicode) (BSD-2-Clause). Their licences are next to
the files in `assets`. The citation styles are those of the [Citation Style Language project](https://citationstyles.org/)
(CC BY-SA 3.0); see [crates/write-cite/data](crates/write-cite/data/README.md). The dictionaries come from
[LibreOffice](https://github.com/LibreOffice/dictionaries) (LGPL and others); see
[crates/write-spell/words](crates/write-spell/words/README.md). The text of the Qur'an is that of the
[Tanzil Project](https://tanzil.net) (CC BY 3.0, not to be changed); see
[crates/write-quran/data](crates/write-quran/data/README.md).
