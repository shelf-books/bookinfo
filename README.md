# bookinfo

[![OpenSSF Best Practices](https://www.bestpractices.dev/projects/18793/badge)](https://www.bestpractices.dev/projects/18793)

Look up books from your code: millions of books and authors with series, ISBNs,
editions, descriptions, ratings, covers and similar books. Free, no API key, no sign-up.

| Language | Install | Guide |
| --- | --- | --- |
| Python | `pip install bookinfo` | [packages/python](packages/python) |
| JavaScript, TypeScript | `npm install bookinfo-client` | [packages/typescript](packages/typescript) |
| Go | `go get github.com/shelf-books/bookinfo/packages/go` | [packages/go](packages/go) |
| Rust | `cargo add bookinfo` | [packages/rust](packages/rust) |
| Ruby | `gem install bookinfo` | [packages/ruby](packages/ruby) |
| Kotlin, Android | `implementation("bid.shlf:bookinfo:3.1.0")` | [packages/kotlin](packages/kotlin) |

```python
import bookinfo

bookinfo.isbn("978-0-7475-3269-9").title  # "Harry Potter and the Philosopher's Stone"

for book in bookinfo.search("dune", tag="science-fiction", limit=5):
    print(book.year, book.title)
```

Every client has the same calls, named the way its language does it:

| Call | Answer |
| --- | --- |
| `search` | Books by title, author or ISBN, with filters |
| `suggest` | Autocomplete for authors and books |
| `work`, `works`, `editions` | Everything known about a book, several books at once, or editions page by page |
| `find_works`, `find_authors` | Books and authors by an id of another site, like `ol:OL893414W` |
| `similar`, `recommend` | Books like one book, or like several |
| `random` | A random popular book |
| `isbn`, `isbns`, `check_isbn` | Books by ISBN, and ISBN validation and conversion |
| `search_authors`, `author`, `authors`, `author_works` | Authors and their books |
| `search_series`, `series` | Series in reading order |
| `catalogue`, `tags`, `tag`, `languages` | The most read books of a language or genre |
| `changes` | What readers corrected since a time |
| `facts`, `find_facts`, `suspects` | What book websites state, and where it looks wrong |
| `book_url`, `author_url`, `series_url` | Addresses of pages on [shlf.bid](https://shlf.bid) |
| `cover_url`, `photo_url` | Addresses of cover and author images (AVIF) |
| `isbn_cover_url` | Address that redirects to the cover of the book with an ISBN |

They retry rate limits and outages, and report failures with a status, a code and a
message. The API works without a client too: [shlf.bid/api](https://shlf.bid/api),
[reference](https://shlf.bid/docs).

[![Run in Postman](https://run.pstmn.io/button.svg)](https://god.gw.postman.com/run-collection/60993900-5a48c6de-ba6e-4e22-9f15-0bbbeb5e1551?action=collection%2Ffork&source=rip_markdown&collection-url=entityId%3D60993900-5a48c6de-ba6e-4e22-9f15-0bbbeb5e1551%26entityType%3Dcollection%26workspaceId%3D8bf4b341-2878-4e2b-8e35-98ef9a6a3bb6)

Every request of the API, also as [postman.json](postman.json) to import.

AI assistants can use the free MCP server `https://shlf.bid/mcp`, no login:

[![Add to Cursor](https://cursor.com/deeplink/mcp-install-dark.svg)](https://cursor.com/en/install-mcp?name=shelf&config=eyJ1cmwiOiJodHRwczovL3NobGYuYmlkL21jcCJ9)
[![Add to VS Code](https://img.shields.io/badge/VS_Code-Add_MCP_server-0098FF)](https://vscode.dev/redirect/mcp/install?name=shelf&config=%7B%22type%22%3A%22http%22%2C%22url%22%3A%22https%3A%2F%2Fshlf.bid%2Fmcp%22%7D)

```sh
claude mcp add --transport http shelf https://shlf.bid/mcp
```

## Other languages

Wrote a client for another language?
[Open an issue](https://github.com/shelf-books/bookinfo/issues/new?title=New%20client)
with a link to it, so it can be added as an official client here and on [shlf.bid/api](https://shlf.bid/api#clients).

## Contributing

Found a bug or have an idea? [Open an issue](https://github.com/shelf-books/bookinfo/issues).
[CONTRIBUTING.md](.github/CONTRIBUTING.md) explains how to build, test and change a client,
and [SECURITY.md](.github/SECURITY.md) how to report a vulnerability privately. What changed
in each version is in the [changelog](CHANGELOG.md).

The code is mirrored daily on [Codeberg](https://codeberg.org/shelf-books/bookinfo).

## License

[MIT](LICENSE)
