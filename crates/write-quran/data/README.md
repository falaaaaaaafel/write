# The text of the Qur'an

| File | What | From |
| --- | --- | --- |
| `uthmani.txt.br` | The text that Write puts into documents | The Uthmani text of the [Tanzil Project](https://tanzil.net), version 1.1 |
| `simple-clean.txt.br` | The same in today's spelling and without marks, only to find verses by | The Simple Clean text of the Tanzil Project, version 1.1 |

Each line is a verse, 6,236 in all. The texts are as they came, byte for byte. They are not part of what Write has under
the GPL. Their terms:

> Tanzil Quran Text
> Copyright (C) 2007-2021 Tanzil Project
> License: Creative Commons Attribution 3.0
>
> This copy of the Quran text is carefully produced, highly verified and continuously monitored by a group of
> specialists in Tanzil Project.
>
> TERMS OF USE:
>
> - Permission is granted to copy and distribute verbatim copies of this text, but CHANGING IT IS NOT ALLOWED.
> - This Quran text can be used in any website or application, provided that its source (Tanzil Project) is clearly
>   indicated, and a link is made to tanzil.net to enable users to keep track of changes.
> - This copyright notice shall be included in all verbatim copies of the text, and shall be reproduced appropriately in
>   all files derived from or containing substantial portion of this text.
>
> Please check updates at: <http://tanzil.net/updates/>

The Uthmani text was taken from two places that got it on their own, and both have the same bytes. A test compares what
is here with their SHA-256 sum. The names of the surahs are those of the Ministry of Religious Affairs of Indonesia.

To make the files anew from the texts:

```bash
cargo run --release --example pack -p write-quran -- <uthmani.txt> crates/write-quran/data/uthmani.txt.br
```
