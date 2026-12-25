# Citation styles and languages

`styles.bin` has the citation styles and the words of the languages of the
[Citation Style Language project](https://citationstyles.org/), under the
[Creative Commons Attribution-ShareAlike 3.0 Unported licence](https://creativecommons.org/licenses/by-sa/3.0/).

- Styles: <https://github.com/citation-style-language/styles>, commit `e49c8ee83e9a3ca08936010dcba24f6dc3987c20`
- Languages: <https://github.com/citation-style-language/locales>, commit `3d449eb4123edceeb380795f1e6137e6026801da`

What was changed: comments, empty space, descriptions, dates, addresses and links are left out, and the files are
packed into one. The authors, contributors and translators of each stay in it as they were. Of a style that is only
another name for one that is here, just the names are kept.

To make the file anew, with both repositories at hand:

```bash
cargo run --release --example pack -p write-cite -- <styles> <locales> crates/write-cite/data/styles.bin
```
