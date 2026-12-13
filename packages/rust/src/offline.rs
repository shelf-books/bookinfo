//! The whole book database on this computer: the answers of the API without the network.
//!
//! [`Downloader`] fetches it (about 2 GB) and [`Library`] searches it. It has the calls of
//! [`Client`](crate::Client), takes the same [`Options`](crate::Options) and gives the
//! same answers and errors, usually in well under a millisecond.
//!
//! ```no_run
//! use bookinfo::{Options, offline::{Downloader, Library}};
//!
//! # fn main() -> bookinfo::Result<()> {
//! // Continues where it stopped, and does nothing when the newest catalogue is there.
//! Downloader::new().with_facts().download("books")?;
//!
//! let library = Library::open("books")?.with_data("books")?;
//! let book = library.isbn("978-0-7475-3269-9")?;
//! let options = Options { tag: Some("fantasy"), limit: Some(5), ..Default::default() };
//! for book in library.search("magic school", options)?.results {
//!     println!("{:?} {}", book.year, book.title);
//! }
//! # Ok(())
//! # }
//! ```
//!
//! The modules below are the parts it is built from, for programs that need more than
//! the answers of the API. They number books and authors by popularity; ids are what the
//! API shows.

mod answers;
pub mod books;
mod cursor;
mod download;
pub mod facts;
mod filter;
pub mod isbn;
pub mod languages;
pub mod library;
#[allow(unsafe_code)]
mod mapping;
pub mod names;
pub mod search;
pub mod stores;
pub mod translations;
pub mod words;

pub use answers::{IsbnMatch, Isbns, Page, Works};
pub use download::Downloader;
pub use library::Library;
