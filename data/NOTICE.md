# Data notice: tsk.tsv.gz

`tsk.tsv.gz` holds the cross references of the **Treasury of Scripture Knowledge** (TSK),
compiled from the work of Canne, Browne, Blayney, Scott and others and published about 1880.
The work is in the **public domain**. The MIT license in `../LICENSE` covers this project's
code and does not apply to this data; the data keeps its public-domain status.

The file contains references only: source verse, TSK entry number, and target references.
It contains no Bible text. The source's catchword column, which quotes words and phrases
from each verse, was removed when the file was built.

## Source

- File: `tskxref.txt` from <https://github.com/ariseshinestudio/TSK> (repository at commit `a0d8d507e3e5ab53c6e0c15d4574de91e8030a6d`),
  raw URL <https://raw.githubusercontent.com/ariseshinestudio/TSK/main/tskxref.txt>.
- sha256 of that file: `6741647c7ab23c3710d1f070a7413994d1059b64dc3e7fc13ebc50f281e35e54`.
- Its `readme.txt` (dated 06/28/2011) describes the columns and the book abbreviations.

## License verification

Checked on 2026-12-27:

1. The GitHub repository description of `ariseshinestudio/TSK`, read through the GitHub API, says:
   "Treasury of Scripture Knowledge (original) Provider: JustVerses.com License: Public Domain
   References: ~382,000".
2. The CrossWire SWORD module of the same work,
   <https://www.crosswire.org/ftpmirror/pub/sword/packages/rawzip/TSK.zip>, has `mods.d/tsk.conf`
   with `DistributionLicense=Public Domain` and
   `About=Treasury of Scripture Knowledge: five-hundred thousand scripture references and parallel
   passages by Canne, Browne, Blayney, Scott, and others about 1880`.

The TSK was published in the 19th century, so its copyright, if any, has long expired.

## How the file was built

`python3 tools/prepare_tsk.py tskxref.txt data/tsk.tsv.gz` builds this file without network
access. It checks the input's sha256 and writes gzip with a fixed timestamp, so rebuilding gives
the same bytes (sha256 `d9a56347f6b10d9044222a3d9d2f05aa84a716d38f81c4d7e1c441d2ce37696d`).

The script changes the source in these ways, and no others:

- It drops the catchword column.
- It writes books as numbers (1 = Genesis to 66 = Revelation) and references as `B.C.V`,
  `B.C.V-V` or `B.C.V-C.V`.
- It splits comma lists into separate references: `ps 33:6,9` becomes Psalms 33:6 and Psalms 33:9.
- It reads 12 SWORD-style links such as `Ge8_16` as plain references (Genesis 8:16), the one
  cross-chapter range `le 12,1-13:59` as Leviticus 12:1-13:59, and the misspelled book `exe 39:2`
  as Ezekiel 39:2.
- It drops 60 tokens that cannot be resolved: fragments that are not references (`SIZE=`,
  `it is:`, `so in:`), references to chapters a book does not have (`phm 2:10,11`, `col 116:16`),
  and ranges that end before they start (`heb 9:21-15`). The script prints the full list.
- It drops one entry whose references were all dropped.

Result: 63,681 entries on 29,055 source verses, with 378,691 references.

## Format

Gzip-compressed, tab-separated text. Lines starting with `#` are comments. Every other line is
one TSK entry:

```
book  chapter  verse  entry  references
43    3        16     1      42.2.14;45.5.8;47.5.19-21;56.3.4;62.4.9;62.4.10;62.4.19
```

Lines are sorted by book, chapter, verse and entry. The library also reads the same format
uncompressed.
