# bookinfo

[![PyPI](https://img.shields.io/pypi/v/bookinfo)](https://pypi.org/project/bookinfo/)

Look up books from Python: millions of books and authors with series, ISBNs, editions,
descriptions, ratings, covers and similar books. Free, no API key, no dependencies.

```sh
pip install bookinfo
```

```python
import bookinfo

book = bookinfo.isbn("978-0-7475-3269-9")
book.title  # "Harry Potter and the Philosopher's Stone"
book.authors[0].name  # "J. K. Rowling"
book.stats.rating  # 4.2

for book in bookinfo.search("dune", limit=3):
    print(book.year, book.title)
```

## Books

```python
work = bookinfo.work(82563)  # everything known about one book
work.description.text
work.series  # SeriesPlace(name="Harry Potter", position=1, next=82537, ...)
work.editions[0].publisher
work.pages, work.characters, work.awards

bookinfo.work(82563, language="de").title  # "Harry Potter und der Stein der Weisen"
bookinfo.works([82563, 82537])  # up to 100 books at once
bookinfo.similar(82563, limit=5)  # books like this one
bookinfo.recommend([82563, 27482])  # books like all of these, up to 10
bookinfo.random(tag="fantasy", cover=True)
bookinfo.editions(82563, language="de", limit=50)  # editions page by page
bookinfo.find_works("ol:OL82563W")  # books behind an id of another site
```

## Search and browse

```python
bookinfo.search("dune", tag="science-fiction", year_to=1970, limit=100)
bookinfo.catalogue("de", tag="fantasy", sort="rating")  # most read books of a language
bookinfo.suggest("tolk")  # autocomplete: authors and books
bookinfo.tags()  # genres and topics with book counts
bookinfo.tag("fantasy")  # the tag in every language, with label and book count
bookinfo.languages()
bookinfo.changes(1766500000).results  # what readers corrected since then
```

| Option | Meaning |
| --- | --- |
| `language` | Catalogue code like `"en"` or `"de"` |
| `author`, `tag` | Author id, slug from `tags()`. `ghosts,-romance` needs one tag and leaves out another |
| `year_from`, `year_to` | First published between these years |
| `cover` | `True` for books with a cover, `False` for books without |
| `limit`, `page` | Up to 250 books per page, and the first 2,500 books |
| `cursor` | How many books to skip instead of `page`, to go further than 2,500 in `catalogue`, `author_works`, `editions` and `changes` |
| `sort` | `popular`, `year`, `newest`, `title` or `rating`, in `search`, `catalogue` and `author_works` |

Options set to `None` are ignored, so optional filters can be passed straight through.

## Authors and series

```python
hit = bookinfo.search_authors("tolkien")[0]
author = bookinfo.author(hit.id)  # bio, life dates, awards, links
bookinfo.authors([23919, 79034])  # up to 100 authors at once
bookinfo.author_works(hit.id, sort="year")

hit = bookinfo.search_series("discworld", language="en")[0]
for volume in bookinfo.series(hit.id).works:
    print(volume.position, volume.title)
```

## ISBNs

```python
bookinfo.isbn("0747532699")  # ISBN-10 or ISBN-13, dashes allowed
bookinfo.isbns(["9780747532699", "123"])  # {"9780747532699": Book(...)}, known ones only

check = bookinfo.check_isbn("0-306-40615-2")
check.valid, check.isbn13  # True, "9780306406157"
```

## Facts from book websites

```python
facts = bookinfo.facts("work", 82563, site="goodreads")  # what each site states
facts.records[0].url
facts.records[0].facts[0].sites  # how many sites agree

bookinfo.find_facts("wikidata", "author", "Q34660")  # entries behind a site's own id
bookinfo.suspects(check="birth_dates", limit=50).results  # facts that look wrong
```

## Pages and images

```python
bookinfo.book_url(book)  # page of the book on shlf.bid, in its language
bookinfo.author_url(author, "de")
bookinfo.series_url(series)

bookinfo.cover_url(book, width=640)  # 160, 320 or 640, None without a cover
bookinfo.isbn_cover_url("9780747532699")  # redirects to the cover, 404 without one
bookinfo.photo_url(author)  # 96 or 192, None without a photo
```

## Results

Results are frozen dataclasses from `bookinfo.models` with full type hints. Unknown
values are `None`, unknown lists are empty.

## Errors

```python
try:
    book = bookinfo.isbn("0000000000")
except bookinfo.NotFoundError:
    print("No such book")
except bookinfo.NetworkError:
    print("You seem to be offline")
```

| Error | Raised when |
| --- | --- |
| `NotFoundError` | The book, author, series or ISBN is unknown |
| `InvalidParameterError` | An option or ISBN is not valid, the message says which |
| `RateLimitError` | Too many requests, see `error.retry_after` |
| `UnavailableError` | The server is down or starting |
| `NetworkError` | The server could not be reached |

All of them are a `BookInfoError`, which also covers anything unexpected. Each has a
`message`, the HTTP `status` and the API's `code`.

The last three are retried with growing pauses before they are raised. Create your own
client to change that:

```python
books = bookinfo.BookInfo(timeout=30, retries=5)
books.search("foundation")
```

## Upgrading from 3

- `works` is `work_count` on authors found by a search, tags and languages, and
  `language.code` is `language.language`.
- `tag()` returns a list with the tag of every language.
- `identifiers` is gone, use `records`. `edition.price` is gone, use `edition.list_price`.

## Upgrading from 2

- Lists come as a plain `list`: drop `.results`, `.tags`, `.languages` and `.suggestions`.
- `paginate` and `more` are gone: ask for up to 250 books with `limit`, then use `page`.
- `isbn()` returns the book itself, `isbns()` a dictionary.
- `cover_url` and `photo_url` take a book or an author instead of ids.
- `book.url`, `book.covers` and `author.photos` are gone: use `book_url`, `cover_url` and
  `photo_url`.
- `edition.format` became the list `edition.formats`, `author.works` became
  `author.work_count`.
- Python 3.10 or newer.

## Example app

[examples/flask_app](https://github.com/shelf-books/bookinfo/tree/main/packages/python/examples/flask_app)
is a small book browser:

```sh
uv run --with flask flask --app examples/flask_app/app run
```
