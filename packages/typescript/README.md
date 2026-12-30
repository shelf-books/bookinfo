# bookinfo-client

Look up books from JavaScript and TypeScript: millions of books and authors with series,
ISBNs, editions, descriptions, ratings, covers and similar books. Free, no API key, no
dependencies. Runs in browsers, Node.js, Deno and Bun.

```sh
npm install bookinfo-client
```

```ts
import { bookinfo } from 'bookinfo-client';

const book = await bookinfo.isbn('978-0-7475-3269-9');
book.title; // "Harry Potter and the Philosopher's Stone"
book.stats?.rating; // 4.2
bookinfo.coverUrl(book, 640); // undefined for a book without a cover
bookinfo.isbnCoverUrl('9780747532699'); // redirects to the cover, 404 without one

for (const { year, title } of await bookinfo.search('dune', { yearTo: 1970, limit: 5 })) {
  console.log(year, title);
}
```

## Calls

```ts
await bookinfo.work(82563, { language: 'de' }); // everything known about a book
await bookinfo.works([82563, 82537]); // up to 100 books at once
await bookinfo.similar(82563);
await bookinfo.recommend([82563, 27482]); // books like all of these, up to 10
await bookinfo.random({ tag: 'fantasy', cover: true });
await bookinfo.editions(82563, { language: 'de', limit: 50 }); // page by page
await bookinfo.findWorks('ol:OL82563W'); // books behind an id of another site

await bookinfo.catalogue('en', { tag: 'fantasy', sort: 'rating' }); // most read books
await bookinfo.suggest('tolk'); // autocomplete: authors and books
await bookinfo.tags();
await bookinfo.tag('fantasy'); // the tag in every language, with label and book count
await bookinfo.languages();
await bookinfo.changes(1766500000); // what readers corrected since then

await bookinfo.isbns(['9780747532699']); // Map of ISBN-13 to book, known ones only
await bookinfo.checkIsbn('0-306-40615-2'); // { valid, isbn13, isbn10 }

await bookinfo.searchAuthors('tolkien');
await bookinfo.author(23919); // bio, life dates, awards, links
await bookinfo.authorWorks(23919, { sort: 'year' });
await bookinfo.authors([23919, 79034]); // up to 100 authors at once

await bookinfo.searchSeries('discworld', { language: 'en' });
await bookinfo.series(82563); // its works in reading order

await bookinfo.facts('work', 82563, { site: 'goodreads' }); // what book websites state
await bookinfo.findFacts('wikidata', 'author', 'Q34660'); // entries behind a site's own id
await bookinfo.suspects({ check: 'birth_dates' }); // entries whose facts look wrong

bookinfo.bookUrl(book); // pages on shlf.bid, also authorUrl and seriesUrl
```

`search`, `catalogue`, `authorWorks` and `random` take the filters `author` (id), `tag`
(slug from `tags()`, or several like `ghosts,-romance`), `yearFrom`, `yearTo` and `cover`,
the first three also a `sort`. They return up to 250 books per `page` with `limit`. A
`cursor`, the number of books to skip, replaces `page` and goes past the first 2,500 in
`catalogue`, `authorWorks`, `editions` and `changes`. Most calls take a `language`. Values
the API does not know are missing.

## Errors

Failures reject with a `BookInfoError`:

```ts
import { BookInfoError } from 'bookinfo-client';

try {
  await bookinfo.isbn('0000000000');
} catch (error) {
  if (error instanceof BookInfoError) {
    error.status; // 404, or 0 when the server could not be reached
    error.code; // 'not_found'
  }
}
```

Rate limits, outages and network failures are retried first. Every call takes a `signal`
to abort it. Create your own client to change the defaults:

```ts
import { BookInfo } from 'bookinfo-client';

const books = new BookInfo({ timeout: 30_000, retries: 5 });
```

## Upgrading from 1

- `works` is `workCount` on authors found by a search, tags and languages, and
  `language.code` is `language.language`.
- `tag()` resolves to a list with the tag of every language.
- `identifiers` is gone, use `records`. `edition.price` is gone, use `edition.listPrice`.

## License

MIT
