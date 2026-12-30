// Copyright the bookinfo contributors
// SPDX-License-Identifier: MIT

use crate::http::{self, Attempt, USER_AGENT};
use crate::{
    Author, AuthorHit, Book, CatalogueTag, Changes, Edition, Error, Facts, IsbnCheck,
    Kind, Language, Options, Result, Series, SeriesHit, Sort, Suggestion, SuspectOptions,
    Suspects, Work,
};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::time::Duration;
use ureq::Agent;

const BASE_URL: &str = "https://shlf.bid";
const TIMEOUT: Duration = Duration::from_secs(10);

type Query<'a> = [(&'a str, &'a str)];

#[derive(Deserialize)]
struct Results<T> {
    results: Vec<T>,
}

#[derive(Deserialize)]
struct Isbn {
    isbn: String,
    isbn10: Option<String>,
}

#[derive(Deserialize)]
struct Isbns {
    results: Vec<Isbn>,
    missing: Vec<Isbn>,
}

#[derive(Deserialize)]
struct IsbnMatch {
    isbn: String,
    book: Book,
}

/// Calls the API and blocks until it answers. Cheap to clone, and clones share
/// their connections.
#[derive(Clone, Debug)]
pub struct Client {
    agent: Agent,
    base_url: String,
    retries: u32,
}

impl Default for Client {
    fn default() -> Self {
        Client {
            agent: agent(TIMEOUT),
            base_url: BASE_URL.to_string(),
            retries: 2,
        }
    }
}

impl Client {
    /// A client with a timeout of 10 seconds and 2 retries.
    pub fn new() -> Self {
        Client::default()
    }

    pub fn with_base_url(self, base_url: &str) -> Self {
        Client {
            base_url: base_url.trim_end_matches('/').to_string(),
            ..self
        }
    }

    /// The time one attempt may take.
    pub fn with_timeout(self, timeout: Duration) -> Self {
        Client {
            agent: agent(timeout),
            ..self
        }
    }

    /// Extra attempts after rate limits, outages and network failures.
    pub fn with_retries(self, retries: u32) -> Self {
        Client { retries, ..self }
    }

    /// Finds books by title, author or ISBN. Uses every option.
    pub fn search(&self, query: &str, options: Options<'_>) -> Result<Vec<Book>> {
        self.list("search", &[("q", query)], options)
    }

    /// Completes the text of a search box. Uses `language` and `limit`.
    pub fn suggest(&self, query: &str, options: Options<'_>) -> Result<Vec<Suggestion>> {
        self.list("suggest", &[("q", query)], options)
    }

    /// Everything known about a book. Uses `language`.
    pub fn work(&self, id: u32, options: Options<'_>) -> Result<Work> {
        self.get(&format!("works/{id}"), &[], options)
    }

    /// Up to 100 books, skipping unknown ids. Uses `language`.
    pub fn works(&self, ids: &[u32], options: Options<'_>) -> Result<Vec<Book>> {
        self.list("works", &[("ids", &joined(ids))], options)
    }

    /// The books that an id of another site belongs to, like `ol:OL893414W`. Uses
    /// `language`.
    pub fn find_works(&self, record: &str, options: Options<'_>) -> Result<Vec<Book>> {
        self.list("works", &[("record", record)], options)
    }

    /// The editions of a book. Uses `language`, `limit`, `page` and `cursor`.
    pub fn editions(&self, id: u32, options: Options<'_>) -> Result<Vec<Edition>> {
        self.list(&format!("works/{id}/editions"), &[], options)
    }

    /// Books like this one. Uses `language` and `limit`.
    pub fn similar(&self, id: u32, options: Options<'_>) -> Result<Vec<Book>> {
        self.recommend(&[id], options)
    }

    /// Books like all of up to 10 books. Uses `language` and `limit`.
    pub fn recommend(&self, ids: &[u32], options: Options<'_>) -> Result<Vec<Book>> {
        self.list("recommend", &[("ids", &joined(ids))], options)
    }

    /// A popular book. Uses `language` and the filters.
    pub fn random(&self, options: Options<'_>) -> Result<Book> {
        let options = Options {
            sort: Some(Sort::Random),
            limit: Some(1),
            ..options
        };
        let book = self.search("", options)?.pop();
        book.ok_or_else(|| Error::Api {
            status: 404,
            code: "not_found".to_string(),
            message: "No book matches".to_string(),
        })
    }

    /// The book behind an ISBN-10 or ISBN-13, dashes allowed.
    pub fn isbn(&self, isbn: &str) -> Result<Book> {
        let path = format!("isbn/{}", segment(isbn));
        let found: IsbnMatch = self.get(&path, &[], Options::default())?;
        Ok(found.book)
    }

    /// The books behind up to 100 ISBNs by ISBN-13. Unknown and invalid ones are
    /// missing from the map.
    pub fn isbns(&self, isbns: &[&str]) -> Result<HashMap<String, Book>> {
        let isbns = isbns.join(",");
        let found = self.list("isbn", &[("isbns", &isbns)], Options::default())?;
        Ok(found
            .into_iter()
            .map(|found: IsbnMatch| (found.isbn, found.book))
            .collect())
    }

    /// Validates any ISBN and converts between ISBN-10 and ISBN-13.
    pub fn check_isbn(&self, isbn: &str) -> Result<IsbnCheck> {
        let found: Isbns = self.get("isbn", &[("isbns", isbn)], Options::default())?;
        let known = found.results.into_iter().chain(found.missing).next();
        Ok(known.map_or_else(IsbnCheck::default, |found| IsbnCheck {
            valid: true,
            isbn13: Some(found.isbn),
            isbn10: found.isbn10,
        }))
    }

    /// Finds authors by name. Uses `limit`, `page` and `cursor`.
    pub fn search_authors(
        &self,
        query: &str,
        options: Options<'_>,
    ) -> Result<Vec<AuthorHit>> {
        self.list("authors", &[("q", query)], options)
    }

    /// Up to 100 authors, skipping unknown ids.
    pub fn authors(&self, ids: &[u32]) -> Result<Vec<AuthorHit>> {
        self.list("authors", &[("ids", &joined(ids))], Options::default())
    }

    /// The authors that an id of another site belongs to, like `ol:OL79034A`.
    pub fn find_authors(&self, record: &str) -> Result<Vec<AuthorHit>> {
        self.list("authors", &[("record", record)], Options::default())
    }

    /// Everything known about an author. Uses `language`.
    pub fn author(&self, id: u32, options: Options<'_>) -> Result<Author> {
        self.get(&format!("authors/{id}"), &[], options)
    }

    /// The books of an author. Uses every option, but not [`Sort::Random`].
    pub fn author_works(&self, id: u32, options: Options<'_>) -> Result<Vec<Book>> {
        self.list(&format!("authors/{id}/works"), &[], options)
    }

    /// Finds series by name. Uses `language`, `limit`, `page` and `cursor`.
    pub fn search_series(
        &self,
        query: &str,
        options: Options<'_>,
    ) -> Result<Vec<SeriesHit>> {
        self.list("series", &[("q", query)], options)
    }

    /// A series with its books in reading order. Uses `language`.
    pub fn series(&self, id: u32, options: Options<'_>) -> Result<Series> {
        self.get(&format!("series/{id}"), &[], options)
    }

    /// The most read books of a language. Uses every option but `language`.
    pub fn catalogue(&self, language: &str, options: Options<'_>) -> Result<Vec<Book>> {
        let language = Some(language);
        self.search(
            "",
            Options {
                language,
                ..options
            },
        )
    }

    /// Every tag of a language, English by default, with its number of books.
    /// Uses `language`.
    pub fn tags(&self, options: Options<'_>) -> Result<Vec<CatalogueTag>> {
        self.list("tags", &[], options)
    }

    /// A tag in every language, most used first.
    pub fn tag(&self, slug: &str) -> Result<Vec<CatalogueTag>> {
        self.list("tags", &[("slug", slug)], Options::default())
    }

    /// Every language with its number of books.
    pub fn languages(&self) -> Result<Vec<Language>> {
        self.list("languages", &[], Options::default())
    }

    /// What readers corrected since a time in Unix seconds. Uses `limit`, `page` and
    /// `cursor`.
    pub fn changes(&self, since: u64, options: Options<'_>) -> Result<Changes> {
        self.get("changes", &[("since", &since.to_string())], options)
    }

    /// What book websites state about an entry, or only what `site` states.
    pub fn facts(&self, kind: Kind, id: u32, site: Option<&str>) -> Result<Facts> {
        let query: Vec<_> = site.map(|site| ("site", site)).into_iter().collect();
        self.get(
            &format!("facts/{}/{id}", kind.name()),
            &query,
            Options::default(),
        )
    }

    /// The entries that a book website's own id belongs to.
    pub fn find_facts(
        &self,
        site: &str,
        kind: Kind,
        site_id: &str,
    ) -> Result<Vec<Facts>> {
        let query = [("site", site), ("kind", kind.name()), ("id", site_id)];
        self.list("facts", &query, Options::default())
    }

    /// Entries whose facts look wrong.
    pub fn suspects(&self, options: SuspectOptions<'_>) -> Result<Suspects> {
        let pairs = options.query();
        let query: Vec<_> = pairs
            .iter()
            .map(|(name, text)| (*name, text.as_str()))
            .collect();
        self.get("facts/suspects", &query, Options::default())
    }

    /// The address of the page of a book, in its language.
    pub fn book_url(&self, book: &Book) -> String {
        self.address(&format!("book/{}/{}", book.id, book.language))
    }

    /// The address of the page of an author in a language like `en`.
    pub fn author_url(&self, author_id: u32, language: &str) -> String {
        self.address(&format!("author/{author_id}/{language}"))
    }

    /// The address of the page of a series in a language like `en`.
    pub fn series_url(&self, series_id: u32, language: &str) -> String {
        self.address(&format!("series/{series_id}/{language}"))
    }

    /// The address of an AVIF cover 160, 320 or 640 pixels wide.
    pub fn cover_url(&self, book: &Book, width: u32) -> Option<String> {
        let path = format!("book/{}/{}/{width}.avif", book.id, book.language);
        book.cover.then(|| self.address(&path))
    }

    /// An address that redirects to the AVIF cover 160, 320 or 640 pixels wide of the
    /// book with an ISBN, or answers 404 without one.
    pub fn isbn_cover_url(&self, isbn: &str, width: u32) -> String {
        let isbn = segment(isbn);
        self.address(&format!("api/v1/isbn/{isbn}/cover?width={width}"))
    }

    /// The address of an AVIF photo 96 or 192 pixels wide, for authors whose
    /// `photo` is true.
    pub fn photo_url(&self, author_id: u32, width: u32) -> String {
        self.address(&format!("author/{author_id}/{width}.avif"))
    }

    fn address(&self, path: &str) -> String {
        format!("{}/{path}", self.base_url)
    }

    fn list<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &Query<'_>,
        options: Options<'_>,
    ) -> Result<Vec<T>> {
        let found: Results<T> = self.get(path, query, options)?;
        Ok(found.results)
    }

    fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &Query<'_>,
        options: Options<'_>,
    ) -> Result<T> {
        let body = http::retry(self.retries, || self.download(path, query, options))?;
        serde_json::from_str(&body).map_err(Error::Decode)
    }

    fn download(
        &self,
        path: &str,
        query: &Query<'_>,
        options: Options<'_>,
    ) -> Attempt<String> {
        let request = self.agent.get(self.address(&format!("api/v1/{path}")));
        let request = request.query_pairs(query.iter().copied());
        let request = request.query_pairs(options.query());
        Ok(http::send(request)?.body_mut().read_to_string()?)
    }
}

fn agent(timeout: Duration) -> Agent {
    let config = Agent::config_builder()
        .user_agent(USER_AGENT)
        .timeout_global(Some(timeout))
        .http_status_as_error(false);
    config.build().into()
}

/// Percent-encodes text for one segment of a path.
fn segment(text: &str) -> String {
    let encode = |byte: u8| match byte {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
            char::from(byte).to_string()
        }
        _ => format!("%{byte:02X}"),
    };
    text.bytes().map(encode).collect()
}

fn joined(ids: &[u32]) -> String {
    ids.iter().map(u32::to_string).collect::<Vec<_>>().join(",")
}
