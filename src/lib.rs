//! Looks up the cross references the Treasury of Scripture Knowledge (TSK, about 1880, public
//! domain) lists for one Bible verse.
//!
//! The crate works with references only. It does not fetch, display, search or ship Bible text,
//! and it makes no network calls. The data file it reads, `data/tsk.tsv.gz`, holds verse
//! numbers and nothing else.
//!
//! ```no_run
//! use xref::{Index, Verse};
//!
//! let idx = Index::load("data/tsk.tsv.gz")?;
//! let verse = Verse::parse("John 3:16")?;
//! for entry in idx.lookup(verse, Some(5))? {
//!     for r in &entry.references {
//!         println!("{}\t{}\t{}", entry.entry, r, r.osis());
//!     }
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod books;
mod gzip;
mod index;
mod reference;

pub use books::{
    BOOK_COUNT, UnknownBook, book_name, book_osis, chapter_count, find_book, is_book,
    normalize_book,
};
pub use index::{
    BadData, Entry, Index, LoadError, MAX_DATA_BYTES, dedupe, flatten, reference_count,
};
pub use reference::{BadReference, Reference, Verse};
