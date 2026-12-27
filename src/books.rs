//! The 66 books of the Protestant canon, numbered 1 (Genesis) to 66 (Revelation), with their
//! names, OSIS abbreviations, chapter counts (KJV) and the spellings [`find_book`] accepts.

use std::fmt;

/// How many books there are.
pub const BOOK_COUNT: u8 = 66;

const NAMES: [&str; 66] = [
    "Genesis",
    "Exodus",
    "Leviticus",
    "Numbers",
    "Deuteronomy",
    "Joshua",
    "Judges",
    "Ruth",
    "1 Samuel",
    "2 Samuel",
    "1 Kings",
    "2 Kings",
    "1 Chronicles",
    "2 Chronicles",
    "Ezra",
    "Nehemiah",
    "Esther",
    "Job",
    "Psalms",
    "Proverbs",
    "Ecclesiastes",
    "Song of Solomon",
    "Isaiah",
    "Jeremiah",
    "Lamentations",
    "Ezekiel",
    "Daniel",
    "Hosea",
    "Joel",
    "Amos",
    "Obadiah",
    "Jonah",
    "Micah",
    "Nahum",
    "Habakkuk",
    "Zephaniah",
    "Haggai",
    "Zechariah",
    "Malachi",
    "Matthew",
    "Mark",
    "Luke",
    "John",
    "Acts",
    "Romans",
    "1 Corinthians",
    "2 Corinthians",
    "Galatians",
    "Ephesians",
    "Philippians",
    "Colossians",
    "1 Thessalonians",
    "2 Thessalonians",
    "1 Timothy",
    "2 Timothy",
    "Titus",
    "Philemon",
    "Hebrews",
    "James",
    "1 Peter",
    "2 Peter",
    "1 John",
    "2 John",
    "3 John",
    "Jude",
    "Revelation",
];

const OSIS: [&str; 66] = [
    "Gen", "Exod", "Lev", "Num", "Deut", "Josh", "Judg", "Ruth", "1Sam", "2Sam", "1Kgs", "2Kgs",
    "1Chr", "2Chr", "Ezra", "Neh", "Esth", "Job", "Ps", "Prov", "Eccl", "Song", "Isa", "Jer",
    "Lam", "Ezek", "Dan", "Hos", "Joel", "Amos", "Obad", "Jonah", "Mic", "Nah", "Hab", "Zeph",
    "Hag", "Zech", "Mal", "Matt", "Mark", "Luke", "John", "Acts", "Rom", "1Cor", "2Cor", "Gal",
    "Eph", "Phil", "Col", "1Thess", "2Thess", "1Tim", "2Tim", "Titus", "Phlm", "Heb", "Jas",
    "1Pet", "2Pet", "1John", "2John", "3John", "Jude", "Rev",
];

const CHAPTERS: [u16; 66] = [
    50, 40, 27, 36, 34, 24, 21, 4, 31, 24, 22, 25, 29, 36, 10, 13, 10, 42, 150, 31, 12, 8, 66, 52,
    5, 48, 12, 14, 3, 9, 1, 4, 7, 3, 3, 3, 2, 14, 4, 28, 16, 24, 21, 28, 16, 16, 13, 6, 6, 4, 4, 5,
    3, 6, 4, 3, 1, 13, 5, 5, 3, 5, 1, 1, 1, 22,
];

// Extra spellings, normalized the way `normalize_book` does: lowercase, no spaces or dots,
// a leading ordinal as a digit. The full name and the OSIS abbreviation also match.
const ALIASES: [&[&str]; 66] = [
    &["gen", "ge", "gn"],
    &["exod", "exo", "ex"],
    &["lev", "le", "lv"],
    &["num", "nu", "nm", "nb"],
    &["deut", "deu", "de", "dt"],
    &["josh", "jos", "jsh"],
    &["judg", "jdg", "jg", "jdgs"],
    &["ru", "rth", "rut"],
    &["1sam", "1sa", "1sm", "1s"],
    &["2sam", "2sa", "2sm", "2s"],
    &["1kgs", "1ki", "1kin", "1kg", "1k"],
    &["2kgs", "2ki", "2kin", "2kg", "2k"],
    &["1chr", "1ch", "1chron"],
    &["2chr", "2ch", "2chron"],
    &["ezr"],
    &["neh", "ne"],
    &["esth", "est", "es"],
    &["jb"],
    &["ps", "psa", "psalm", "pss", "psm", "pslm"],
    &["prov", "pro", "prv", "pr"],
    &["eccl", "eccles", "ecc", "ec", "qoh"],
    &[
        "song",
        "songofsongs",
        "sos",
        "so",
        "sng",
        "canticles",
        "cant",
    ],
    &["isa", "is"],
    &["jer", "je", "jr"],
    &["lam", "la"],
    &["ezek", "eze", "ezk"],
    &["dan", "da", "dn"],
    &["hos", "ho"],
    &["jl", "joe"],
    &["am"],
    &["obad", "ob"],
    &["jon", "jnh"],
    &["mic", "mc"],
    &["nah", "na"],
    &["hab", "hb"],
    &["zeph", "zep", "zp"],
    &["hag", "hg"],
    &["zech", "zec", "zc"],
    &["mal", "ml"],
    &["matt", "mat", "mt"],
    &["mk", "mrk", "mr"],
    &["lk", "luk", "lu"],
    &["jn", "jhn", "joh"],
    &["ac", "act"],
    &["rom", "ro", "rm"],
    &["1cor", "1co"],
    &["2cor", "2co"],
    &["gal", "ga"],
    &["eph", "ephes"],
    &["phil", "php", "pp"],
    &["col"],
    &["1thess", "1thes", "1th"],
    &["2thess", "2thes", "2th"],
    &["1tim", "1ti", "1tm"],
    &["2tim", "2ti", "2tm"],
    &["tit", "ti"],
    &["phlm", "philem", "phm"],
    &["heb"],
    &["jas", "jm"],
    &["1pet", "1pe", "1pt", "1p"],
    &["2pet", "2pe", "2pt", "2p"],
    &["1jn", "1jhn", "1jo", "1j"],
    &["2jn", "2jhn", "2jo", "2j"],
    &["3jn", "3jhn", "3jo", "3j"],
    &["jd"],
    &["rev", "re", "rv", "revelations"],
];

/// A book name that matches no book, or the start of more than one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownBook {
    /// The name as given.
    pub name: String,
    /// Books whose names start with it, when there are several; empty when there are none.
    pub candidates: Vec<String>,
}

impl fmt::Display for UnknownBook {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.candidates.is_empty() {
            write!(f, "unknown book \"{}\"", self.name)
        } else {
            write!(
                f,
                "\"{}\" could be {}",
                self.name,
                self.candidates.join(", ")
            )
        }
    }
}

impl std::error::Error for UnknownBook {}

/// True when `book` is a book number, 1 to 66.
pub fn is_book(book: u8) -> bool {
    (1..=BOOK_COUNT).contains(&book)
}

/// The English name of `book`, such as "1 John".
///
/// # Panics
///
/// Panics unless `is_book(book)`.
pub fn book_name(book: u8) -> &'static str {
    NAMES[index(book)]
}

/// The OSIS abbreviation of `book`, such as "1John".
///
/// # Panics
///
/// Panics unless `is_book(book)`.
pub fn book_osis(book: u8) -> &'static str {
    OSIS[index(book)]
}

/// How many chapters `book` has in the KJV.
///
/// # Panics
///
/// Panics unless `is_book(book)`.
pub fn chapter_count(book: u8) -> u16 {
    CHAPTERS[index(book)]
}

fn index(book: u8) -> usize {
    assert!(is_book(book), "no book {book}");
    usize::from(book - 1)
}

/// Finds the book a name or abbreviation names: "Genesis", "Gen", "gn", "1 John", "I John",
/// "First John", "1Jn", "Song of Songs", "Ps.", or the OSIS abbreviation. A unique start of a
/// full name, three letters or longer, also matches ("Deuter").
pub fn find_book(name: &str) -> Result<u8, UnknownBook> {
    let unknown = |candidates| UnknownBook {
        name: name.to_string(),
        candidates,
    };
    let key = normalize_book(name);
    if key.is_empty() {
        return Err(unknown(Vec::new()));
    }
    let exact = (0..NAMES.len()).find(|&i| {
        key == normalize_book(NAMES[i])
            || key == OSIS[i].to_ascii_lowercase()
            || ALIASES[i].contains(&key.as_str())
    });
    if let Some(i) = exact {
        return Ok(book_number(i));
    }
    let starts: Vec<usize> = if key.len() >= 3 {
        (0..NAMES.len())
            .filter(|&i| normalize_book(NAMES[i]).starts_with(&key))
            .collect()
    } else {
        Vec::new()
    };
    match starts[..] {
        [i] => Ok(book_number(i)),
        _ => Err(unknown(
            starts.iter().map(|&i| NAMES[i].to_string()).collect(),
        )),
    }
}

fn book_number(i: usize) -> u8 {
    u8::try_from(i + 1).expect("66 books fit in u8")
}

/// Lowercases `name`, drops spaces and dots, and writes a leading ordinal ("I", "II", "III",
/// "First", "2nd") as a digit: "I John" and "1 john" both become "1john".
pub fn normalize_book(name: &str) -> String {
    let lower = name.to_ascii_lowercase().replace('.', " ");
    let words: Vec<&str> = lower
        .split(' ')
        .map(str::trim_ascii)
        .filter(|w| !w.is_empty())
        .collect();
    let mut out = String::new();
    for (i, word) in words.iter().enumerate() {
        if i == 0 && words.len() > 1 {
            out.push_str(ordinal_digit(word));
        } else {
            out.push_str(word);
        }
    }
    out
}

fn ordinal_digit(word: &str) -> &str {
    match word {
        "i" | "1st" | "first" => "1",
        "ii" | "2nd" | "second" => "2",
        "iii" | "3rd" | "third" => "3",
        _ => word,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book(name: &str) -> u8 {
        find_book(name).unwrap_or_else(|e| panic!("{name}: {e}"))
    }

    #[test]
    fn find_book_reads_full_names_and_common_abbreviations() {
        assert_eq!(book("Genesis"), 1);
        assert_eq!(book("gen"), 1);
        assert_eq!(book("Gn"), 1);
        assert_eq!(book("Ps."), 19);
        assert_eq!(book("Psalm"), 19);
        assert_eq!(book("Song of Songs"), 22);
        assert_eq!(book("song of solomon"), 22);
        assert_eq!(book("Phil"), 50);
        assert_eq!(book("Phlm"), 57);
        assert_eq!(book("Judg"), 7);
        assert_eq!(book("Jude"), 65);
        assert_eq!(book("Rev"), 66);
        assert_eq!(book("Revelation"), 66);
    }

    #[test]
    fn find_book_reads_numbered_books_in_each_spelling() {
        assert_eq!(book("1 John"), 62);
        assert_eq!(book("1John"), 62);
        assert_eq!(book("I John"), 62);
        assert_eq!(book("First John"), 62);
        assert_eq!(book("1 Jn"), 62);
        assert_eq!(book("III John"), 64);
        assert_eq!(book("2 Kgs"), 12);
        assert_eq!(book("2nd Kings"), 12);
        assert_eq!(book("1Thess"), 52);
    }

    #[test]
    fn find_book_takes_a_unique_start_of_a_full_name() {
        assert_eq!(book("Deuter"), 5);
        assert_eq!(book("Lamen"), 25);
    }

    #[test]
    fn find_book_names_the_candidates_when_a_start_is_ambiguous() {
        assert_eq!(
            find_book("Jud"),
            Err(UnknownBook {
                name: "Jud".into(),
                candidates: vec!["Judges".into(), "Jude".into()],
            })
        );
    }

    #[test]
    fn find_book_refuses_unknown_and_empty_names() {
        assert_eq!(
            find_book("Hezekiah"),
            Err(UnknownBook {
                name: "Hezekiah".into(),
                candidates: vec![],
            })
        );
        assert!(find_book("  ").is_err());
        assert!(find_book("Jo").is_err());
    }

    #[test]
    fn book_tables_agree_on_names_osis_and_chapters() {
        assert_eq!(book_name(62), "1 John");
        assert_eq!(book_osis(62), "1John");
        assert_eq!(chapter_count(19), 150);
        assert_eq!(chapter_count(31), 1);
        assert!(is_book(66));
        assert!(!is_book(0));
        assert!(!is_book(67));
        for b in 1..=BOOK_COUNT {
            assert_eq!(book(book_name(b)), b);
            assert_eq!(book(book_osis(b)), b);
        }
    }
}
