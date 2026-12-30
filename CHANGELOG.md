# Changelog

What changed for users of each package. Every version is also a
[release](https://github.com/shelf-books/bookinfo/releases) with its own notes.

## 2026-12-30

Python 4.1.0, TypeScript 2.1.0, Go 1.3.0, Rust 3.1.0, Ruby 2.1.0, Kotlin 3.1.0

- New: `isbn_cover_url` gives an address that redirects to the cover of the book with an ISBN,
  without looking up the book first.
- Security: there is a
  [security policy](https://github.com/shelf-books/bookinfo/blob/main/.github/SECURITY.md),
  and CodeQL, Semgrep and a fuzz test check every change.

## 2026-12-29

Kotlin 3.0.0

- OkHttp is gone. Requests use the client that Java and Android bring, which makes apps
  without OkHttp smaller.
- Breaking: `BookInfo` takes a function that sends the requests instead of an `OkHttpClient`.

## 2026-12-26

Python 4.0.1, TypeScript 2.0.1

- Python: connections are closed right after a failed request.
- TypeScript: a `baseUrl` with very many slashes no longer takes long to read. Only one slash
  at its end is removed.

## 2026-12-24

Python 4.0.0, TypeScript 2.0.0, Go 1.2.0, Rust 3.0.0, Ruby 2.0.0, Kotlin 2.0.0

The API of shlf.bid has new names and routes, so older versions no longer work fully.

- New: editions of a book page by page, books and authors by an id of another site like
  `ol:OL893414W`, several authors at once, what readers corrected since a time, pages of
  author and series searches, a limit for suggestions and random order.
- Breaking, except in Go: `works` is `work_count` on authors found by a search, tags and
  languages, and the `code` of a language is `language`. `tag` returns a list with the tag of
  every language.
- Breaking in Python, TypeScript, Rust and Ruby: `identifiers` is gone, use `records`. The
  `price` of an edition is gone, use `list_price`.
- Go: the deprecated `Identifiers` and `Edition.Price` are always empty, use `Records` and
  `ListPrice`.

## 2026-12-23

Kotlin 1.0.0

- First release of the Kotlin and Android client.

## 2026-12-19

Python 3.2.0, TypeScript 1.1.0, Go 1.1.0, Rust 2.0.0, Ruby 1.2.0

- New: addresses of book, author and series pages on shlf.bid, the facts book websites state,
  library records with links, and page count, translator, narrator and list price of editions.
- New, except in Rust, which has it since 1.1.0: `cursor` to go past the first 2,500 books of
  a list.
- Cover and photo links use the new addresses.
- Breaking in Go: the module moved from `github.com/tn3w/bookinfo/packages/go` to
  `github.com/shelf-books/bookinfo/packages/go`.
- Breaking in Rust: the feature `offline` is gone.

## 2026-12-13

Rust 1.1.0, 1.1.1, 1.2.0, 1.3.0

- New feature `offline`: download the whole book database once and answer every call from
  disk. Later versions made its searches faster and better.
- `Options` has a new field `cursor`.

## 2026-12-12

Python 3.0.0 and 3.1.0, TypeScript 1.0.0 and 1.0.1, Go 1.0.0, Rust 1.0.0, Ruby 1.0.0 and 1.1.0

- First releases of the TypeScript, Go, Rust and Ruby clients.
- Python 3.0.0, breaking: lists come as plain lists, `isbn()` returns the book itself, and
  books carry ratings.
- Python 3.1.0 and Ruby 1.1.0: errors to catch by name, like `NotFoundError`.

## 2026-12-10

Python 2.0.0

- No dependencies: the standard library replaces httpx.
- Result lists can be iterated directly, options set to `None` are ignored, and
  `BookInfoError` has `retry_after`.
- Breaking: `BookInfo` no longer takes `transport` and has no `close()` or context manager.
  Network failures raise `BookInfoError` with the code `network_error`.

## 2026-12-06

Python 0.1.0, 0.1.1, 1.0.0

- First release: a typed client with search, works, authors, series, ISBNs, tags,
  recommendations and cover addresses.
- 1.0.0 converts answers about three times faster and retries lost connections and timeouts.
