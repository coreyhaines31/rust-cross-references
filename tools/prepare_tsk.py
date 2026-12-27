#!/usr/bin/env python3
"""Prepare data/tsk.tsv from the public-domain TSK file tskxref.txt.

Usage:
    python3 tools/prepare_tsk.py path/to/tskxref.txt data/tsk.tsv.gz

A destination ending in .gz is written as gzip with a fixed timestamp, so the
same input always gives the same bytes. Any other destination is plain text.

Input: tskxref.txt from https://github.com/ariseshinestudio/TSK (public domain).
Download it yourself; this script makes no network calls.

The output keeps only references. The source's "word" column (TSK catchwords and
phrases quoted from the verse) is dropped, so no Bible text is written.

Output columns, tab-separated, one line per TSK entry:
    book  chapter  verse  entry  references
book is 1 (Genesis) to 66 (Revelation); entry is the TSK sort order within the
verse. references is ';'-separated, each one of:
    B.C.V          a verse
    B.C.V-V        a range inside one chapter
    B.C.V-C.V      a range across chapters
Comma lists in the source ("ps 33:6,9") become separate references.
"""

import gzip
import hashlib
import io
import re
import sys

# sha256 of the tskxref.txt this repository's data/tsk.tsv was built from.
EXPECTED_SHA256 = "6741647c7ab23c3710d1f070a7413994d1059b64dc3e7fc13ebc50f281e35e54"

# Abbreviations from the source's readme.txt, in book-key order (1..66).
ABBREVS = [
    "ge", "ex", "le", "nu", "de", "jos", "jud", "ru", "1sa", "2sa", "1ki", "2ki",
    "1ch", "2ch", "ezr", "ne", "es", "job", "ps", "pr", "ec", "so", "isa", "jer",
    "la", "eze", "da", "ho", "joe", "am", "ob", "jon", "mic", "na", "hab", "zep",
    "hag", "zec", "mal", "mt", "mr", "lu", "joh", "ac", "ro", "1co", "2co", "ga",
    "eph", "php", "col", "1th", "2th", "1ti", "2ti", "tit", "phm", "heb", "jas",
    "1pe", "2pe", "1jo", "2jo", "3jo", "jude", "re",
]
BOOK_OF = {a: i + 1 for i, a in enumerate(ABBREVS)}
# One reference in the source spells Ezekiel "exe" (Ezek 32:30, "exe 39:2").
TYPO_ABBREVS = {"exe": 26}

# Chapters per book (KJV), used to drop references that cannot exist.
CHAPTERS = [
    50, 40, 27, 36, 34, 24, 21, 4, 31, 24, 22, 25, 29, 36, 10, 13, 10, 42, 150, 31,
    12, 8, 66, 52, 5, 48, 12, 14, 3, 9, 1, 4, 7, 3, 3, 3, 2, 14, 4, 28, 16, 24, 21,
    28, 16, 16, 13, 6, 6, 4, 4, 5, 3, 6, 4, 3, 1, 13, 5, 5, 3, 5, 1, 1, 1, 22,
]

PLAIN = re.compile(r"^([1-3]?[a-z]+) (\d+):(\d+(?:-\d+)?(?:,\d+(?:-\d+)?)*)$")
# "le 12,1-13:59": Leviticus 12:1 to 13:59.
CROSS = re.compile(r"^([1-3]?[a-z]+) (\d+),(\d+)-(\d+):(\d+)$")
# SWORD-style links such as "Ge8_16" (Genesis 8:16).
LINK = re.compile(r"^([1-3]?[A-Z][a-z]+)(\d+)_(\d+)$")


def book_key(abbrev):
    return BOOK_OF.get(abbrev) or TYPO_ABBREVS.get(abbrev)


def valid(book, chapter, verse, end_chapter, end_verse):
    if not 1 <= book <= 66:
        return False
    limit = CHAPTERS[book - 1]
    if not (1 <= chapter <= limit and 1 <= end_chapter <= limit):
        return False
    if verse < 1 or end_verse < 1:
        return False
    return (end_chapter, end_verse) >= (chapter, verse)


def fmt(book, chapter, verse, end_chapter, end_verse):
    if (end_chapter, end_verse) == (chapter, verse):
        return f"{book}.{chapter}.{verse}"
    if end_chapter == chapter:
        return f"{book}.{chapter}.{verse}-{end_verse}"
    return f"{book}.{chapter}.{verse}-{end_chapter}.{end_verse}"


def convert(token, stats):
    """Returns the normalized references for one source token."""
    m = PLAIN.match(token)
    if m:
        book = book_key(m.group(1))
        if book is None:
            stats["dropped"].append(token)
            return []
        if m.group(1) in TYPO_ABBREVS:
            stats["fixed"].append(token)
        chapter = int(m.group(2))
        out = []
        for part in m.group(3).split(","):
            lo, _, hi = part.partition("-")
            lo = int(lo)
            hi = int(hi) if hi else lo
            if valid(book, chapter, lo, chapter, hi):
                out.append(fmt(book, chapter, lo, chapter, hi))
            else:
                stats["dropped"].append(token)
        return out
    m = CROSS.match(token)
    if m and book_key(m.group(1)):
        book = book_key(m.group(1))
        c1, v1, c2, v2 = (int(g) for g in m.groups()[1:])
        stats["fixed"].append(token)
        if valid(book, c1, v1, c2, v2):
            return [fmt(book, c1, v1, c2, v2)]
        stats["dropped"].append(token)
        return []
    m = LINK.match(token)
    if m and book_key(m.group(1).lower()):
        book = book_key(m.group(1).lower())
        chapter, verse = int(m.group(2)), int(m.group(3))
        stats["fixed"].append(token)
        if valid(book, chapter, verse, chapter, verse):
            return [fmt(book, chapter, verse, chapter, verse)]
    stats["dropped"].append(token)
    return []


def main(src, dst):
    raw = open(src, "rb").read()
    digest = hashlib.sha256(raw).hexdigest()
    if digest != EXPECTED_SHA256:
        sys.exit(f"{src}: sha256 {digest} does not match {EXPECTED_SHA256}")
    stats = {"dropped": [], "fixed": []}
    rows = []
    # latin-1 keeps every byte; a few catchwords hold non-ASCII letters.
    for n, line in enumerate(raw.decode("latin-1").splitlines(), 1):
        cols = line.split("\t")
        if len(cols) != 6:
            sys.exit(f"{src}:{n}: expected 6 columns, found {len(cols)}")
        if not all(c.isascii() for c in cols[:4] + cols[5:]):
            sys.exit(f"{src}:{n}: unexpected non-ASCII reference data")
        book, chapter, verse, entry = (int(c) for c in cols[:4])
        # cols[4] is the TSK catchword (quoted Bible text). It is not used.
        refs = []
        for token in cols[5].split(";"):
            token = re.sub(r",\s+", ",", token.strip())
            if token:
                refs.extend(convert(token, stats))
        if not valid(book, chapter, verse, chapter, verse):
            sys.exit(f"{src}:{n}: bad source verse {book}.{chapter}.{verse}")
        if refs:
            rows.append((book, chapter, verse, entry, ";".join(refs)))
    rows.sort(key=lambda r: r[:4])
    out = io.StringIO()
    out.write("# Treasury of Scripture Knowledge (about 1880) cross references. Public domain.\n")
    out.write(f"# Built by tools/prepare_tsk.py from ariseshinestudio/TSK tskxref.txt (sha256 {digest}).\n")
    out.write("# References only: the source's catchword column is not included.\n")
    out.write("# book\tchapter\tverse\tentry\treferences (B.C.V, B.C.V-V or B.C.V-C.V, ';'-separated)\n")
    for row in rows:
        out.write("\t".join(str(c) for c in row) + "\n")
    body = out.getvalue().encode("ascii")
    if dst.endswith(".gz"):
        with open(dst, "wb") as f:
            with gzip.GzipFile(filename="", mode="wb", fileobj=f, compresslevel=9, mtime=0) as gz:
                gz.write(body)
    else:
        with open(dst, "wb") as f:
            f.write(body)
    total = sum(r[4].count(";") + 1 for r in rows)
    print(f"entries: {len(rows)}  references: {total}")
    print(f"normalized tokens ({len(stats['fixed'])}): {' | '.join(stats['fixed'])}")
    print(f"dropped tokens ({len(stats['dropped'])}): {' | '.join(stats['dropped'])}")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(sys.argv[1], sys.argv[2])
