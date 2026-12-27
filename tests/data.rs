//! Tests against the bundled TSK data, data/tsk.tsv.gz. Expected values were read from the
//! source file, ariseshinestudio/TSK tskxref.txt, not from this library's output.

use std::sync::OnceLock;

use xref::{Index, Verse, flatten, reference_count};

fn bundled() -> &'static Index {
    static INDEX: OnceLock<Index> = OnceLock::new();
    INDEX.get_or_init(|| {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/data/tsk.tsv.gz");
        Index::load(path).expect("bundled data loads")
    })
}

fn verse(text: &str) -> Verse {
    Verse::parse(text).expect("valid verse")
}

fn look(text: &str, limit: Option<usize>) -> Vec<String> {
    let entries = bundled().lookup(verse(text), limit).expect("good data");
    flatten(&entries).iter().map(ToString::to_string).collect()
}

#[test]
fn bundled_data_has_every_tsk_entry() {
    assert_eq!(bundled().verse_count(), 29055);
    assert_eq!(bundled().entry_count(), 63681);
}

#[test]
fn john_3_16_lists_tsks_three_entries_in_order() {
    let entries = bundled().lookup(verse("John 3:16"), None).unwrap();
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].entry, 1);
    assert_eq!(entries[2].entry, 3);
    assert_eq!(reference_count(&entries), 17);
    assert_eq!(
        look("John 3:16", None),
        [
            "Luke 2:14",
            "Romans 5:8",
            "2 Corinthians 5:19-21",
            "Titus 3:4",
            "1 John 4:9",
            "1 John 4:10",
            "1 John 4:19",
            "John 1:14",
            "John 1:18",
            "Genesis 22:12",
            "Mark 12:6",
            "Romans 5:10",
            "Romans 8:32",
            "John 3:15",
            "Matthew 9:13",
            "1 Timothy 1:15",
            "1 Timothy 1:16",
        ]
    );
}

#[test]
fn genesis_1_1_keeps_ranges_and_splits_comma_lists() {
    let entries = bundled().lookup(verse("Gen 1:1"), None).unwrap();
    // TSK numbers Genesis 1:1's first entry 2.
    assert_eq!(entries[0].entry, 2);
    assert_eq!(entries[0].references[0].to_string(), "Proverbs 8:22-24");
    assert_eq!(entries[0].references[3].to_string(), "John 1:1-3");
    let all = look("Gen 1:1", None);
    assert!(all.iter().any(|r| r == "Psalms 33:6"));
    assert!(all.iter().any(|r| r == "Psalms 33:9"));
    assert!(!all.iter().any(|r| r == "Psalms 33:6-9"));
    assert_eq!(all.len(), 66);
}

#[test]
fn genesis_1_26_drops_references_repeated_from_an_earlier_entry() {
    let v = verse("Genesis 1:26");
    assert_eq!(reference_count(&bundled().entries(v).unwrap()), 40);
    let entries = bundled().lookup(v, None).unwrap();
    assert_eq!(reference_count(&entries), 32);
    assert_eq!(entries[2].references.len(), 10);
    assert_eq!(entries[2].references[7].to_string(), "Acts 17:20");
}

#[test]
fn the_limit_cuts_across_entries_in_tsk_order() {
    let nine = look("John 3:16", Some(9));
    assert_eq!(nine.len(), 9);
    assert_eq!(nine[7], "John 1:14");
    assert_eq!(nine[8], "John 1:18");
    let ten = look("Ps 23:1", Some(10));
    assert_eq!(ten.len(), 10);
    assert_eq!(ten[0], "Psalms 79:13");
    assert_eq!(ten[9], "Micah 5:2");
}

#[test]
fn numbered_and_one_chapter_books_resolve() {
    assert_eq!(
        look("1 Jn 4:8", Some(5)),
        [
            "1 John 2:4",
            "1 John 2:9",
            "1 John 3:6",
            "John 8:54",
            "John 8:55"
        ]
    );
    let jude = bundled().lookup(verse("Jude 3"), None).unwrap();
    assert_eq!(jude.len(), 5);
    assert_eq!(jude[4].references[0].to_string(), "Ephesians 1:1");
}

#[test]
fn a_cross_chapter_range_from_the_source_survives() {
    assert_eq!(
        look("Lev 7:21", Some(3)),
        ["Leviticus 5:2", "Leviticus 5:3", "Leviticus 12:1-13:59"]
    );
}

#[test]
fn verses_tsk_does_not_list_come_back_empty() {
    assert!(look("Ps 23:7", None).is_empty());
    assert!(look("Jude 26", None).is_empty());
}

#[test]
fn every_verse_in_the_bundled_data_parses() {
    // Reads every entry once, so a damaged reference anywhere in the file fails here.
    let idx = bundled();
    let mut references = 0;
    for book in 1..=xref::BOOK_COUNT {
        for chapter in 1..=xref::chapter_count(book) {
            for v in 1..=176 {
                let v = Verse {
                    book,
                    chapter,
                    verse: v,
                };
                references += reference_count(&idx.entries(v).unwrap());
            }
        }
    }
    assert_eq!(references, 378_691);
}
