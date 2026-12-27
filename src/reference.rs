//! Verses and references: parsing what a person types, and writing references back out.

use std::fmt;
use std::str::FromStr;

use crate::books::{book_name, book_osis, chapter_count, find_book};

/// One verse: book 1 to 66, chapter and verse from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Verse {
    pub book: u8,
    pub chapter: u16,
    pub verse: u16,
}

/// A reference to one verse or a range of verses in one book. A single verse has
/// `end_chapter == chapter` and `end_verse == verse`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Reference {
    pub book: u8,
    pub chapter: u16,
    pub verse: u16,
    pub end_chapter: u16,
    pub end_verse: u16,
}

/// Text that is not a verse reference, with the reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadReference {
    /// The text as given.
    pub input: String,
    /// Why it was refused, as a sentence fragment such as "no verse number".
    pub reason: String,
}

impl BadReference {
    fn new(input: &str, reason: impl Into<String>) -> Self {
        BadReference {
            input: input.to_string(),
            reason: reason.into(),
        }
    }
}

impl fmt::Display for BadReference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{}\": {}", self.input, self.reason)
    }
}

impl std::error::Error for BadReference {}

impl Verse {
    /// Parses one verse as a person writes it: "John 3:16", "Gen 1:1", "1 Jn 4.8", "Ps. 23:1",
    /// "I Kings 8:27", or OSIS "John.3.16". In a book with one chapter, a bare number is the
    /// verse: "Jude 3" is Jude 1:3. Ranges ("John 3:16-17") and whole chapters ("John 3") are
    /// refused.
    pub fn parse(text: &str) -> Result<Verse, BadReference> {
        let input = text.trim_ascii();
        let bad = |reason: String| BadReference::new(input, reason);
        let bytes = input.as_bytes();
        // The book is everything before the trailing run of digits, ':', '.' and spaces.
        let mut cut = bytes.len();
        while cut > 0 && is_number_char(bytes[cut - 1]) {
            cut -= 1;
        }
        let mut start = cut;
        while start < bytes.len() && matches!(bytes[start], b' ' | b'.') {
            start += 1;
        }
        let book_part = input[..cut].trim_ascii();
        let numbers = input[start..].trim_ascii();
        if book_part.is_empty() {
            return Err(bad("no book name".into()));
        }
        if numbers.is_empty() {
            return Err(bad("no chapter and verse".into()));
        }
        if input.contains(['-', ',', ';']) {
            return Err(bad("give one verse, not a range or list".into()));
        }
        let book = find_book(book_part).map_err(|e| bad(e.to_string()))?;
        let (chapter, verse) = match numbers.find(':').or_else(|| numbers.find('.')) {
            Some(sep) => (
                parse_number(numbers[..sep].trim_ascii(), input)?,
                parse_number(numbers[sep + 1..].trim_ascii(), input)?,
            ),
            None => {
                let verse = parse_number(numbers, input)?;
                if chapter_count(book) > 1 {
                    return Err(bad("no verse number (write chapter:verse)".into()));
                }
                (1, verse)
            }
        };
        let chapters = chapter_count(book);
        if chapter < 1 || chapter > chapters {
            let noun = if chapters == 1 { "chapter" } else { "chapters" };
            return Err(bad(format!(
                "{} has {chapters} {noun}, not {chapter}",
                book_name(book)
            )));
        }
        if verse < 1 {
            return Err(bad("verse numbers start at 1".into()));
        }
        Ok(Verse {
            book,
            chapter,
            verse,
        })
    }

    /// The verse as an OSIS reference, "John.3.16".
    pub fn osis(&self) -> String {
        format!("{}.{}.{}", book_osis(self.book), self.chapter, self.verse)
    }
}

impl FromStr for Verse {
    type Err = BadReference;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Verse::parse(s)
    }
}

/// The verse as "John 3:16".
impl fmt::Display for Verse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {}:{}",
            book_name(self.book),
            self.chapter,
            self.verse
        )
    }
}

impl Reference {
    /// True when the reference covers more than one verse.
    pub fn is_range(&self) -> bool {
        self.end_chapter != self.chapter || self.end_verse != self.verse
    }

    /// The reference in OSIS form: "Rom.5.8" or "Prov.8.22-Prov.8.24".
    pub fn osis(&self) -> String {
        let osis = book_osis(self.book);
        let mut out = format!("{osis}.{}.{}", self.chapter, self.verse);
        if self.is_range() {
            out.push_str(&format!("-{osis}.{}.{}", self.end_chapter, self.end_verse));
        }
        out
    }

    /// Parses the compact form the data file uses: "43.3.16", "20.8.22-24" or "3.12.1-13.59".
    pub fn parse_compact(text: &str) -> Result<Reference, BadReference> {
        let bad = |reason: String| BadReference::new(text, reason);
        let (head, tail) = match text.split_once('-') {
            Some((head, tail)) => (head, Some(tail)),
            None => (text, None),
        };
        let head: Vec<&str> = head.split('.').collect();
        let [book, chapter, verse] = head[..] else {
            return Err(bad("expected book.chapter.verse".into()));
        };
        let book = parse_number(book, text)?;
        if !(1..=66).contains(&book) {
            return Err(bad(format!("no book {book}")));
        }
        let book = u8::try_from(book).expect("book is 1 to 66");
        let chapter = parse_number(chapter, text)?;
        let verse = parse_number(verse, text)?;
        let (end_chapter, end_verse) = match tail.map(|t| t.split('.').collect::<Vec<_>>()) {
            None => (chapter, verse),
            Some(end) => match end[..] {
                [v] => (chapter, parse_number(v, text)?),
                [c, v] => (parse_number(c, text)?, parse_number(v, text)?),
                _ => return Err(bad("bad range end".into())),
            },
        };
        let last = chapter_count(book);
        if chapter < 1 || verse < 1 || end_verse < 1 || chapter > last || end_chapter > last {
            return Err(bad("no such chapter or verse".into()));
        }
        if (end_chapter, end_verse) < (chapter, verse) {
            return Err(bad("range ends before it starts".into()));
        }
        Ok(Reference {
            book,
            chapter,
            verse,
            end_chapter,
            end_verse,
        })
    }
}

/// The reference as "Romans 5:8", "Proverbs 8:22-24" or "Leviticus 12:1-13:59".
impl fmt::Display for Reference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {}:{}",
            book_name(self.book),
            self.chapter,
            self.verse
        )?;
        if self.end_chapter != self.chapter {
            write!(f, "-{}:{}", self.end_chapter, self.end_verse)
        } else if self.end_verse != self.verse {
            write!(f, "-{}", self.end_verse)
        } else {
            Ok(())
        }
    }
}

fn is_number_char(c: u8) -> bool {
    c.is_ascii_digit() || matches!(c, b':' | b'.' | b' ')
}

// One to four ASCII digits.
fn parse_number(digits: &str, input: &str) -> Result<u16, BadReference> {
    if digits.is_empty() || digits.len() > 4 || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return Err(BadReference::new(input, format!("bad number \"{digits}\"")));
    }
    Ok(digits.parse().expect("four digits fit in u16"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verse(book: u8, chapter: u16, verse: u16) -> Verse {
        Verse {
            book,
            chapter,
            verse,
        }
    }

    #[track_caller]
    fn parses(text: &str, want: Verse) {
        assert_eq!(Verse::parse(text), Ok(want), "{text}");
    }

    #[track_caller]
    fn refuses(text: &str, reason_part: &str) {
        match Verse::parse(text) {
            Ok(v) => panic!("{text:?} parsed as {v:?}"),
            Err(e) => assert!(
                e.reason.contains(reason_part),
                "{text:?}: reason {:?} lacks {reason_part:?}",
                e.reason
            ),
        }
    }

    #[test]
    fn verse_parse_reads_common_forms() {
        parses("John 3:16", verse(43, 3, 16));
        parses("Gen 1:1", verse(1, 1, 1));
        parses("  ps 23:1 ", verse(19, 23, 1));
        parses("Ps. 119:105", verse(19, 119, 105));
        parses("John.3.16", verse(43, 3, 16));
        parses("Song of Solomon 2:1", verse(22, 2, 1));
    }

    #[test]
    fn verse_parse_reads_numbered_books() {
        parses("1 John 4:8", verse(62, 4, 8));
        parses("1 Jn 4.8", verse(62, 4, 8));
        parses("1John4:8", verse(62, 4, 8));
        parses("I Kings 8:27", verse(11, 8, 27));
        parses("2 Cor 5:17", verse(47, 5, 17));
    }

    #[test]
    fn verse_parse_reads_a_bare_verse_in_a_one_chapter_book() {
        parses("Jude 3", verse(65, 1, 3));
        parses("3 John 4", verse(64, 1, 4));
        refuses("John 3", "no verse number");
    }

    #[test]
    fn verse_parse_refuses_what_is_not_one_verse() {
        refuses("", "no book name");
        refuses("3:16", "no book name");
        refuses("John", "no chapter and verse");
        refuses("John 3:16-17", "not a range");
        refuses("John 3:16,18", "not a range");
        refuses("Hezekiah 1:1", "unknown book");
        refuses("Jud 1:1", "could be Judges, Jude");
        refuses("John 22:1", "John has 21 chapters, not 22");
        refuses("Obad 2:1", "Obadiah has 1 chapter, not 2");
        refuses("John 3:0", "verse numbers start at 1");
        refuses("John 3:16:2", "bad number");
        refuses("John 3:x", "no chapter and verse");
        refuses("John 99999:1", "bad number");
    }

    #[test]
    fn verse_parse_trims_ascii_whitespace_only() {
        parses("\tPs 23:1\r\n", verse(19, 23, 1));
        parses("Ps\t23:1", verse(19, 23, 1));
        // A no-break space is not trimmed, so the numbers are not at the end.
        refuses("Ps 23:1\u{a0}", "no chapter and verse");
    }

    #[test]
    fn verses_and_references_print_as_names_and_osis() {
        let v = verse(62, 4, 8);
        assert_eq!(v.to_string(), "1 John 4:8");
        assert_eq!(v.osis(), "1John.4.8");
        assert_eq!("1 Jn 4:8".parse::<Verse>(), Ok(v));
    }

    #[test]
    fn reference_parse_compact_reads_verses_and_ranges() {
        let one = Reference::parse_compact("45.5.8").unwrap();
        assert_eq!(
            one,
            Reference {
                book: 45,
                chapter: 5,
                verse: 8,
                end_chapter: 5,
                end_verse: 8
            }
        );
        assert!(!one.is_range());
        assert_eq!(one.to_string(), "Romans 5:8");
        assert_eq!(one.osis(), "Rom.5.8");
        let range = Reference::parse_compact("20.8.22-24").unwrap();
        assert!(range.is_range());
        assert_eq!(range.to_string(), "Proverbs 8:22-24");
        assert_eq!(range.osis(), "Prov.8.22-Prov.8.24");
        let across = Reference::parse_compact("3.12.1-13.59").unwrap();
        assert_eq!(
            across,
            Reference {
                book: 3,
                chapter: 12,
                verse: 1,
                end_chapter: 13,
                end_verse: 59
            }
        );
        assert_eq!(across.to_string(), "Leviticus 12:1-13:59");
        assert_eq!(across.osis(), "Lev.12.1-Lev.13.59");
    }

    #[test]
    fn reference_parse_compact_refuses_impossible_references() {
        for text in [
            "67.1.1",
            "0.1.1",
            "1.51.1",
            "1.1.0",
            "1.1.5-3",
            "1.2.5-1.9",
            "1.1",
            "x.1.1",
            "",
            "1.1.1-2.3.4",
            "1.1.1-",
        ] {
            assert!(Reference::parse_compact(text).is_err(), "{text:?}");
        }
        assert_eq!(
            Reference::parse_compact("70.1.1").unwrap_err().reason,
            "no book 70"
        );
    }
}
