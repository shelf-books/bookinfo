use crate::{
    Author, AuthorHit, Book, CatalogueTag, Error, IsbnCheck, Language, Options, Result,
    Series, SeriesHit, Suggestion, Work,
};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::thread::sleep;
use std::time::Duration;
use ureq::Agent;
use ureq::http::StatusCode;

const BASE_URL: &str = "https://shlf.bid";
const USER_AGENT: &str = concat!("bookinfo-rust/", env!("CARGO_PKG_VERSION"));
const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_RETRY_SECONDS: u64 = 30;

type Query<'a> = [(&'a str, &'a str)];

#[derive(Deserialize)]
struct Results<T> {
    results: Vec<T>,
}

#[derive(Deserialize)]
struct Suggestions {
    suggestions: Vec<Suggestion>,
}

#[derive(Deserialize)]
struct Tags {
    tags: Vec<CatalogueTag>,
}

#[derive(Deserialize)]
struct Languages {
    languages: Vec<Language>,
}

#[derive(Deserialize)]
struct IsbnMatch {
    isbn: String,
    book: Book,
}

#[derive(Deserialize)]
struct ErrorBody {
    error: ErrorDetails,
}

#[derive(Deserialize)]
struct ErrorDetails {
    code: String,
    message: String,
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

    /// Finds books by title, author or ISBN. Uses every option but `sort`.
    pub fn search(&self, query: &str, options: Options<'_>) -> Result<Vec<Book>> {
        self.list("search", &[("q", query)], options)
    }

    /// Completes the text of a search box. Uses `language`.
    pub fn suggest(&self, query: &str, options: Options<'_>) -> Result<Vec<Suggestion>> {
        let found: Suggestions = self.get("suggest", &[("q", query)], options)?;
        Ok(found.suggestions)
    }

    /// Everything known about a book. Uses `language`.
    pub fn work(&self, id: u32, options: Options<'_>) -> Result<Work> {
        self.get(&format!("works/{id}"), &[], options)
    }

    /// Up to 50 books, skipping unknown ids. Uses `language`.
    pub fn works(&self, ids: &[u32], options: Options<'_>) -> Result<Vec<Book>> {
        self.list("works", &[("ids", &joined(ids))], options)
    }

    /// Books like this one. Uses `language` and `limit`.
    pub fn similar(&self, id: u32, options: Options<'_>) -> Result<Vec<Book>> {
        self.list(&format!("similar/{id}"), &[], options)
    }

    /// Books like all of up to 10 books. Uses `language` and `limit`.
    pub fn recommend(&self, ids: &[u32], options: Options<'_>) -> Result<Vec<Book>> {
        self.list("recommend", &[("ids", &joined(ids))], options)
    }

    /// A popular book. Uses `language` and the filters.
    pub fn random(&self, options: Options<'_>) -> Result<Book> {
        self.get("random", &[], options)
    }

    /// The book behind an ISBN-10 or ISBN-13, dashes allowed.
    pub fn isbn(&self, isbn: &str) -> Result<Book> {
        let path = format!("isbn/{}", segment(isbn));
        let found: IsbnMatch = self.get(&path, &[], Options::default())?;
        Ok(found.book)
    }

    /// The books behind up to 50 ISBNs by ISBN-13. Unknown and invalid ones are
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
        let path = format!("isbn/{}/check", segment(isbn));
        self.get(&path, &[], Options::default())
    }

    /// Finds authors by name. Uses `limit`.
    pub fn search_authors(
        &self,
        query: &str,
        options: Options<'_>,
    ) -> Result<Vec<AuthorHit>> {
        self.list("authors", &[("q", query)], options)
    }

    /// Everything known about an author. Uses `language`.
    pub fn author(&self, id: u32, options: Options<'_>) -> Result<Author> {
        self.get(&format!("authors/{id}"), &[], options)
    }

    /// The books of an author. Uses every option.
    pub fn author_works(&self, id: u32, options: Options<'_>) -> Result<Vec<Book>> {
        self.list(&format!("authors/{id}/works"), &[], options)
    }

    /// Finds series by name. Uses `language` and `limit`.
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
        self.list(&format!("catalogue/{}", segment(language)), &[], options)
    }

    /// Every tag of a language, English by default, with its number of books.
    /// Uses `language`.
    pub fn tags(&self, options: Options<'_>) -> Result<Vec<CatalogueTag>> {
        let found: Tags = self.get("tags", &[], options)?;
        Ok(found.tags)
    }

    /// Every language with its number of books.
    pub fn languages(&self) -> Result<Vec<Language>> {
        let found: Languages = self.get("languages", &[], Options::default())?;
        Ok(found.languages)
    }

    /// The address of an AVIF cover 160, 320 or 640 pixels wide.
    pub fn cover_url(&self, book: &Book, width: u32) -> Option<String> {
        let path = format!("b/{}/{}/{width}.avif", book.id, book.language);
        book.cover.then(|| self.address(&path))
    }

    /// The address of an AVIF photo 96 or 192 pixels wide, for authors whose
    /// `photo` is true.
    pub fn photo_url(&self, author_id: u32, width: u32) -> String {
        self.address(&format!("a/{author_id}/{width}.avif"))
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
        let mut attempt = 0;
        let body = loop {
            let failure = match self.download(path, query, options) {
                Ok(body) => break body,
                Err(failure) => failure,
            };
            if attempt >= self.retries || !failure.temporary {
                return Err(failure.error);
            }
            let delay = failure.retry_after.unwrap_or(2_u64.saturating_pow(attempt));
            sleep(Duration::from_secs(delay.min(MAX_RETRY_SECONDS)));
            attempt += 1;
        };
        serde_json::from_str(&body).map_err(Error::Decode)
    }

    fn download(
        &self,
        path: &str,
        query: &Query<'_>,
        options: Options<'_>,
    ) -> std::result::Result<String, Failure> {
        let request = self.agent.get(self.address(&format!("api/v1/{path}")));
        let request = request.query_pairs(query.iter().copied());
        let request = request.query_pairs(options.query());
        let mut response = request.call().map_err(network_failure)?;
        let body = response
            .body_mut()
            .read_to_string()
            .map_err(network_failure)?;
        if response.status().is_success() {
            return Ok(body);
        }

        let header = response.headers().get("retry-after");
        Err(Failure {
            error: api_error(response.status(), &body),
            temporary: matches!(response.status().as_u16(), 429 | 502 | 503 | 504),
            retry_after: header.and_then(|value| value.to_str().ok()?.parse().ok()),
        })
    }
}

struct Failure {
    error: Error,
    temporary: bool,
    /// Seconds the server asked to wait.
    retry_after: Option<u64>,
}

fn network_failure(error: ureq::Error) -> Failure {
    use ureq::Error::{ConnectionFailed, HostNotFound, Io, Timeout};
    let temporary = matches!(error, Io(_) | Timeout(_) | HostNotFound | ConnectionFailed);
    Failure {
        error: Error::Network(error.into_io()),
        temporary,
        retry_after: None,
    }
}

fn agent(timeout: Duration) -> Agent {
    let config = Agent::config_builder()
        .user_agent(USER_AGENT)
        .timeout_global(Some(timeout))
        .http_status_as_error(false);
    config.build().into()
}

fn api_error(status: StatusCode, body: &str) -> Error {
    let details = serde_json::from_str(body).map(|body: ErrorBody| body.error);
    let details = details.unwrap_or_else(|_| ErrorDetails {
        code: "http_error".to_string(),
        message: status.to_string(),
    });
    Error::Api {
        status: status.as_u16(),
        code: details.code,
        message: details.message,
    }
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
