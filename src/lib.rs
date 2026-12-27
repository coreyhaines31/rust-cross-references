//! Looks up the cross references the Treasury of Scripture Knowledge (TSK, about 1880, public
//! domain) lists for one Bible verse.
//!
//! The crate works with references only. It does not fetch, display, search or ship Bible text,
//! and it makes no network calls. The data file it reads, `data/tsk.tsv.gz`, holds verse
//! numbers and nothing else.

mod books;
mod reference;

pub use books::{
    BOOK_COUNT, UnknownBook, book_name, book_osis, chapter_count, find_book, is_book,
    normalize_book,
};
pub use reference::{BadReference, Reference, Verse};
