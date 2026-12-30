# bookinfo

Look up books from Ruby: millions of books and authors with series, ISBNs, editions,
descriptions, ratings, covers and similar books. Free, no API key, no dependencies.

```sh
gem install bookinfo
```

```ruby
require "bookinfo"

book = Bookinfo.isbn("978-0-7475-3269-9")
book.title # => "Harry Potter and the Philosopher's Stone"
book.stats&.rating # => 4.2
Bookinfo.cover_url(book, width: 640) # nil for a book without a cover
Bookinfo.isbn_cover_url("9780747532699") # redirects to the cover, 404 without one

Bookinfo.search("dune", tag: "science-fiction", year_to: 1970, limit: 5).each do |book|
  puts "#{book.year} #{book.title}"
end
```

## Calls

```ruby
Bookinfo.work(82563, language: "de") # everything known about a book
Bookinfo.works([82563, 82537]) # up to 100 books at once
Bookinfo.similar(82563)
Bookinfo.recommend([82563, 27482]) # books like all of these, up to 10
Bookinfo.random(tag: "fantasy", cover: true)
Bookinfo.editions(82563, language: "de", limit: 50) # page by page
Bookinfo.find_works("ol:OL82563W") # books behind an id of another site

Bookinfo.catalogue("en", tag: "fantasy", sort: :rating) # most read books
Bookinfo.suggest("tolk") # autocomplete: authors and books
Bookinfo.tags
Bookinfo.tag("fantasy") # the tag in every language, with label and book count
Bookinfo.languages
Bookinfo.changes(Time.now - 86_400).results # what readers corrected since then

Bookinfo.isbns(["9780747532699"]) # hash of ISBN-13 to book, known ones only
Bookinfo.check_isbn("0-306-40615-2").isbn13 # => "9780306406157"

author = Bookinfo.search_authors("tolkien").first
Bookinfo.author(author.id) # bio, life dates, awards, links
Bookinfo.author_works(author.id, sort: :year)
Bookinfo.authors([23919, 79034]) # up to 100 authors at once

series = Bookinfo.search_series("discworld", language: "en").first
Bookinfo.series(series.id).works.each { |volume| puts volume.title }

Bookinfo.facts(:work, 82563, site: "goodreads") # what book websites state
Bookinfo.find_facts("wikidata", :author, "Q34660") # entries behind a site's own id
Bookinfo.suspects(check: "birth_dates") # entries whose facts look wrong

Bookinfo.book_url(book) # pages on shlf.bid, also author_url and series_url
```

`search`, `catalogue`, `author_works` and `random` take the filters `author` (id), `tag`
(slug from `tags`, or several like `ghosts,-romance`), `year_from`, `year_to` and `cover`,
the first three also a `sort`. They return up to 250 books per `page` with `limit`. A
`cursor`, the number of books to skip, replaces `page` and goes past the first 2,500 in
`catalogue`, `author_works`, `editions` and `changes`. Most calls take a `language`. Results
are `Data` objects. Unknown values are `nil`, unknown lists are empty.

## Errors

```ruby
begin
  book = Bookinfo.isbn("0000000000")
rescue Bookinfo::NotFoundError
  puts "No such book"
rescue Bookinfo::NetworkError
  puts "You seem to be offline"
end
```

| Error | Raised when |
| --- | --- |
| `NotFoundError` | The book, author, series or ISBN is unknown |
| `InvalidParameterError` | An option or ISBN is not valid, the message says which |
| `RateLimitError` | Too many requests, see `error.retry_after` |
| `UnavailableError` | The server is down or starting |
| `NetworkError` | The server could not be reached |

All of them are a `Bookinfo::Error`, which also covers anything unexpected. Each has a
`message`, the HTTP `status` and the API's `code`.

The last three are retried with growing pauses before they are raised. Create your own
client to change that:

```ruby
books = Bookinfo::Client.new(timeout: 30, retries: 5)
```

## Upgrading from 1

- `works` is `work_count` on authors found by a search, tags and languages, and
  `language.code` is `language.language`.
- `tag` returns a list with the tag of every language.
- `identifiers` is gone, use `records`. `edition.price` is gone, use `edition.list_price`.

## License

MIT
