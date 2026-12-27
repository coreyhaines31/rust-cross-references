//! The cross-reference index: loads the TSK data file and answers lookups by verse.

use std::collections::hash_map::Entry::{Occupied, Vacant};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::io;
use std::path::Path;

use crate::gzip;
use crate::reference::{Reference, Verse};

/// The most bytes a data file may hold once decompressed.
pub const MAX_DATA_BYTES: u64 = 67_108_864;

/// One TSK entry for a verse: the references TSK lists under one catchword, in TSK order.
/// `entry` is TSK's sort order within the verse. The catchword itself is not kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub entry: u64,
    pub references: Vec<Reference>,
}

/// A data file that is not in the format `tools/prepare_tsk.py` writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadData {
    /// The line it failed on, from 1; 0 when the file as a whole is bad.
    pub line: u64,
    pub reason: String,
}

impl BadData {
    fn new(line: u64, reason: impl Into<String>) -> Self {
        BadData {
            line,
            reason: reason.into(),
        }
    }
}

impl fmt::Display for BadData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.reason)
    }
}

impl std::error::Error for BadData {}

/// Why [`Index::load`] failed: the file could not be read, or it is not TSK data.
#[derive(Debug)]
pub enum LoadError {
    Io(io::Error),
    BadData(BadData),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Io(e) => e.fmt(f),
            LoadError::BadData(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            LoadError::Io(e) => Some(e),
            LoadError::BadData(e) => Some(e),
        }
    }
}

impl From<io::Error> for LoadError {
    fn from(e: io::Error) -> Self {
        LoadError::Io(e)
    }
}

impl From<BadData> for LoadError {
    fn from(e: BadData) -> Self {
        LoadError::BadData(e)
    }
}

// Where one verse's lines sit in the text: bytes `from..to`, starting on line `line`.
#[derive(Clone, Copy, Debug)]
struct Span {
    from: usize,
    to: usize,
    line: u64,
}

/// TSK data, indexed by verse. Build one with [`Index::load`] or [`Index::from_bytes`].
///
/// The index keeps the text and finds each verse's lines up front; it parses a verse's
/// references when they are asked for.
#[derive(Clone, Debug)]
pub struct Index {
    text: String,
    spans: HashMap<u64, Span>,
    entries: usize,
}

impl Index {
    /// Reads the data file at `path`: `data/tsk.tsv.gz` or an uncompressed copy of it.
    pub fn load(path: impl AsRef<Path>) -> Result<Index, LoadError> {
        Ok(Index::from_bytes(std::fs::read(path)?)?)
    }

    /// Indexes TSK data given as bytes, gzip-compressed or plain.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Index, BadData> {
        let plain = if gzip::is_gzip(&bytes) {
            gzip::decompress(&bytes, MAX_DATA_BYTES)
                .map_err(|e| BadData::new(0, format!("gzip data is damaged ({e})")))?
        } else {
            bytes
        };
        let text = String::from_utf8(plain).map_err(|_| BadData::new(0, "not UTF-8 text"))?;
        Index::from_text(text)
    }

    /// Indexes TSK data given as text: tab-separated lines of book, chapter, verse, entry and
    /// references, with `#` comment lines. Each verse's lines must be next to each other.
    pub fn from_text(text: impl Into<String>) -> Result<Index, BadData> {
        let text = text.into();
        let mut spans: HashMap<u64, Span> = HashMap::new();
        let mut entries = 0;
        let mut last_key = None;
        for (line, from, to) in lines(&text, 0, text.len(), 1) {
            let fields = Fields::of(&text[from..to], line)?;
            let key = verse_key(fields.number(0)?, fields.number(1)?, fields.number(2)?);
            fields.number(3)?;
            match spans.entry(key) {
                Occupied(mut span) if last_key == Some(key) => span.get_mut().to = to,
                Occupied(_) => {
                    return Err(BadData::new(
                        line,
                        "this verse's lines are not next to each other",
                    ));
                }
                Vacant(slot) => {
                    slot.insert(Span { from, to, line });
                }
            }
            last_key = Some(key);
            entries += 1;
        }
        if entries == 0 {
            return Err(BadData::new(0, "no entries"));
        }
        Ok(Index {
            text,
            spans,
            entries,
        })
    }

    /// How many verses have at least one entry.
    pub fn verse_count(&self) -> usize {
        self.spans.len()
    }

    /// How many entries the data holds, over all verses.
    pub fn entry_count(&self) -> usize {
        self.entries
    }

    /// True when TSK lists cross references for `v`.
    pub fn contains(&self, v: Verse) -> bool {
        self.spans.contains_key(&key_of(v))
    }

    /// The entries TSK lists for `v`, in TSK order, exactly as the data holds them. Empty when
    /// TSK has nothing for `v`.
    pub fn entries(&self, v: Verse) -> Result<Vec<Entry>, BadData> {
        let Some(span) = self.spans.get(&key_of(v)) else {
            return Ok(Vec::new());
        };
        lines(&self.text, span.from, span.to, span.line)
            .map(|(line, from, to)| {
                let fields = Fields::of(&self.text[from..to], line)?;
                let entry = fields.number(3)?;
                let references = fields
                    .references()
                    .split(';')
                    .map(|item| {
                        Reference::parse_compact(item)
                            .map_err(|e| BadData::new(line, e.to_string()))
                    })
                    .collect::<Result<_, _>>()?;
                Ok(Entry { entry, references })
            })
            .collect()
    }

    /// The cross references for `v`: TSK's entries in TSK order, each reference listed once
    /// (where it first appears), entries left empty by that dropped, and at most `limit`
    /// references in all.
    pub fn lookup(&self, v: Verse, limit: Option<usize>) -> Result<Vec<Entry>, BadData> {
        Ok(dedupe(self.entries(v)?, limit))
    }
}

/// Keeps the first appearance of each reference across `entries`, in order, drops entries left
/// empty, and stops after `limit` references when one is given.
pub fn dedupe(entries: Vec<Entry>, limit: Option<usize>) -> Vec<Entry> {
    let cap = limit.unwrap_or(usize::MAX);
    let mut seen: HashSet<Reference> = HashSet::new();
    let mut out = Vec::new();
    for e in entries {
        if seen.len() >= cap {
            break;
        }
        let mut kept = Vec::new();
        for r in e.references {
            if seen.len() < cap && seen.insert(r) {
                kept.push(r);
            }
        }
        if !kept.is_empty() {
            out.push(Entry {
                entry: e.entry,
                references: kept,
            });
        }
    }
    out
}

/// Every reference in `entries`, in order.
pub fn flatten(entries: &[Entry]) -> Vec<Reference> {
    entries
        .iter()
        .flat_map(|e| e.references.iter().copied())
        .collect()
}

/// How many references `entries` hold in all.
pub fn reference_count(entries: &[Entry]) -> usize {
    entries.iter().map(|e| e.references.len()).sum()
}

fn key_of(v: Verse) -> u64 {
    verse_key(u64::from(v.book), u64::from(v.chapter), u64::from(v.verse))
}

fn verse_key(book: u64, chapter: u64, verse: u64) -> u64 {
    book * 1_000_000 + chapter * 1_000 + verse
}

// The entry lines in text[from..to], skipping empty and `#` comment lines, as
// (line number, start, end), numbering the line at `from` as `first_line`.
fn lines(
    text: &str,
    from: usize,
    to: usize,
    first_line: u64,
) -> impl Iterator<Item = (u64, usize, usize)> + '_ {
    let mut at = from;
    let mut line = first_line;
    std::iter::from_fn(move || {
        while at < to {
            let end = text[at..].find('\n').map_or(text.len(), |i| at + i);
            let item = (line, at, end);
            line += 1;
            at = end + 1;
            if end > item.1 && !text[item.1..].starts_with('#') {
                return Some(item);
            }
        }
        None
    })
}

// One entry line split at its four tabs.
struct Fields<'a> {
    fields: [&'a str; 5],
    line: u64,
}

impl<'a> Fields<'a> {
    fn of(text: &'a str, line: u64) -> Result<Self, BadData> {
        let parts: Vec<&str> = text.split('\t').collect();
        let fields = parts.as_slice().try_into().map_err(|_| {
            BadData::new(
                line,
                format!("expected 5 tab-separated fields, found {}", parts.len()),
            )
        })?;
        Ok(Fields { fields, line })
    }

    // Field `i` as a decimal number of 1 to 6 digits.
    fn number(&self, i: usize) -> Result<u64, BadData> {
        let digits = self.fields[i];
        if digits.is_empty() || digits.len() > 6 || !digits.bytes().all(|c| c.is_ascii_digit()) {
            return Err(BadData::new(self.line, "expected a number"));
        }
        Ok(digits.parse().expect("six digits fit in u64"))
    }

    fn references(&self) -> &'a str {
        self.fields[4]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Sample data in the bundled file's format. It is made up for these tests and is not TSK.
    const SAMPLE: &str = "\
# sample data for tests, not TSK
1\t1\t1\t1\t43.1.1-3;58.11.3
1\t1\t1\t2\t19.33.6;43.1.1-3;19.33.9
1\t1\t1\t3\t58.11.3
1\t1\t2\t1\t18.26.7
43\t3\t16\t1\t45.5.8;62.4.9
";

    fn verse(book: u8, chapter: u16, verse: u16) -> Verse {
        Verse {
            book,
            chapter,
            verse,
        }
    }

    fn displays(entries: &[Entry]) -> Vec<String> {
        flatten(entries).iter().map(ToString::to_string).collect()
    }

    fn sample() -> Index {
        Index::from_text(SAMPLE).unwrap()
    }

    fn gzipped(data: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(data).unwrap();
        enc.finish().unwrap()
    }

    #[test]
    fn from_text_counts_verses_and_entries() {
        let idx = sample();
        assert_eq!(idx.verse_count(), 3);
        assert_eq!(idx.entry_count(), 5);
        assert!(idx.contains(verse(1, 1, 1)));
        assert!(!idx.contains(verse(1, 1, 3)));
    }

    #[test]
    fn entries_returns_entries_as_the_data_lists_them() {
        let raw = sample().entries(verse(1, 1, 1)).unwrap();
        assert_eq!(raw.len(), 3);
        assert_eq!(raw[0].entry, 1);
        assert_eq!(raw[1].entry, 2);
        assert_eq!(reference_count(&raw), 6);
        assert_eq!(
            raw[1].references[1],
            Reference {
                book: 43,
                chapter: 1,
                verse: 1,
                end_chapter: 1,
                end_verse: 3
            }
        );
    }

    #[test]
    fn lookup_keeps_each_reference_once_where_it_first_appears() {
        let found = sample().lookup(verse(1, 1, 1), None).unwrap();
        // Entry 3 held only a repeat, so it is gone.
        assert_eq!(found.len(), 2);
        assert_eq!(found[1].entry, 2);
        assert_eq!(
            displays(&found),
            ["John 1:1-3", "Hebrews 11:3", "Psalms 33:6", "Psalms 33:9"]
        );
    }

    #[test]
    fn lookup_stops_at_the_limit_across_entries() {
        let idx = sample();
        let three = idx.lookup(verse(1, 1, 1), Some(3)).unwrap();
        assert_eq!(
            displays(&three),
            ["John 1:1-3", "Hebrews 11:3", "Psalms 33:6"]
        );
        assert_eq!(three.len(), 2);
        let one = idx.lookup(verse(1, 1, 1), Some(1)).unwrap();
        assert_eq!(displays(&one), ["John 1:1-3"]);
        assert_eq!(one.len(), 1);
        assert!(idx.lookup(verse(1, 1, 1), Some(0)).unwrap().is_empty());
    }

    #[test]
    fn lookup_returns_nothing_for_a_verse_without_entries() {
        let idx = sample();
        assert!(idx.lookup(verse(1, 1, 3), None).unwrap().is_empty());
        assert!(idx.lookup(verse(66, 22, 21), Some(5)).unwrap().is_empty());
    }

    #[test]
    fn from_bytes_reads_gzip_and_plain_text_alike() {
        let plain = SAMPLE.as_bytes().to_vec();
        let packed = gzipped(&plain);
        assert_eq!(packed[0], 0x1f);
        let a = Index::from_bytes(plain).unwrap();
        let b = Index::from_bytes(packed).unwrap();
        assert_eq!(a.entry_count(), 5);
        assert_eq!(b.entry_count(), 5);
        assert_eq!(
            displays(&b.lookup(verse(43, 3, 16), None).unwrap()),
            ["Romans 5:8", "1 John 4:9"]
        );
    }

    #[test]
    fn from_text_reports_the_line_of_a_malformed_entry() {
        let err = |text: &str| Index::from_text(text).unwrap_err();
        assert_eq!(
            err("# c\n1\t1\t1\t1\t2.1.1\n1\t1\t2\t1\n"),
            BadData::new(3, "expected 5 tab-separated fields, found 4")
        );
        assert_eq!(
            err("1\tx\t1\t1\t2.1.1\n"),
            BadData::new(1, "expected a number")
        );
        assert_eq!(
            err("1\t1\t1\t1234567\t2.1.1\n"),
            BadData::new(1, "expected a number")
        );
        assert_eq!(
            err("1\t1\t1\t1\t2.1.1\n1\t1\t2\t1\t2.1.1\n1\t1\t1\t2\t2.1.2\n"),
            BadData::new(3, "this verse's lines are not next to each other")
        );
    }

    #[test]
    fn from_bytes_refuses_empty_damaged_and_non_text_data() {
        assert_eq!(
            Index::from_text("# only a comment\n").unwrap_err(),
            BadData::new(0, "no entries")
        );
        assert_eq!(
            Index::from_bytes(vec![0x1f, 0x8b, 8, 0, 0, 0]).unwrap_err(),
            BadData::new(0, "gzip data is damaged (Error.Truncated)")
        );
        assert_eq!(
            Index::from_bytes(vec![0xff, 0xfe, b'\t']).unwrap_err(),
            BadData::new(0, "not UTF-8 text")
        );
    }

    #[test]
    fn lookup_reports_a_bad_reference_with_its_line() {
        let idx = Index::from_text("# c\n1\t1\t1\t1\t2.1.1;70.1.1\n").unwrap();
        assert_eq!(
            idx.lookup(verse(1, 1, 1), None).unwrap_err(),
            BadData::new(2, "\"70.1.1\": no book 70")
        );
        // A comment inside a verse's lines still counts toward the line number.
        let idx = Index::from_text("1\t1\t1\t1\t2.1.1\n# c\n\n1\t1\t1\t2\t2.1.1;\n").unwrap();
        assert_eq!(
            idx.entries(verse(1, 1, 1)).unwrap_err(),
            BadData::new(4, "\"\": expected book.chapter.verse")
        );
    }
}
