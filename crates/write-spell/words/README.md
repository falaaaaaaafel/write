# Words

What Write knows of each language, and where it comes from.

| Files | From | Licence |
| --- | --- | --- |
| `id.aff`, `id.dic` | The Indonesian dictionary of [LibreOffice](https://github.com/LibreOffice/dictionaries/tree/master/id) | [LGPL-3.0](LICENCE-id.txt) |
| `en-US.aff`, `en-US.dic` | The American dictionary of LibreOffice, made from [SCOWL](http://wordlist.aspell.net) | [Several, all free](LICENCE-en-US.txt) |
| `en-GB.aff`, `en-GB.dic` | The British dictionary of LibreOffice, by Marco A.G. Pinto and others | [LGPL](LICENCE-en-GB.txt) |
| `id-common.txt`, `id-names.txt` | Words by how many articles of a sample of the [Indonesian Wikipedia](https://id.wikipedia.org) have them | [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) |
| `en-common.txt` | The same of the [Simple English Wikipedia](https://simple.wikipedia.org) | [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) |
| `id-more.txt`, `en-more.txt`, `id-wrong.txt` | Put together for Write | That of Write |

The dictionaries are as they came. In the lists with `common`, the word that most articles have is the first. A line of
`id-wrong.txt` is a word that many write, and the standard one that is meant.

`cargo run --release -p write-spell --example words -- id-ID suggest < list.txt` tells what Write makes of a list of words.
