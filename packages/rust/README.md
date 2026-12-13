# bookinfo

Look up books from Rust: millions of books and authors with series, ISBNs, editions,
descriptions, ratings, covers and similar books. Free, no API key.

```sh
cargo add bookinfo
```

```rust,no_run
use bookinfo::{Client, Options};

fn main() -> bookinfo::Result<()> {
    let client = Client::new();

    let book = client.isbn("978-0-7475-3269-9")?;
    println!("{} {:?}", book.title, client.cover_url(&book, 640));

    let options = Options { year_to: Some(1970), limit: Some(5), ..Default::default() };
    for book in client.search("dune", options)? {
        println!("{:?} {}", book.year, book.title);
    }
    Ok(())
}
```

There are calls for works, similar books, recommendations, authors, series, ISBNs, tags
and languages, see the [reference](https://docs.rs/bookinfo). Pass `Options::default()` for no options.

The client blocks and needs no async runtime. From async code, call it in
`tokio::task::spawn_blocking` or its like.

## Offline

With the feature `offline` the whole database is on your disk and no call needs the
network. Titles, authors, series, descriptions, editions and ISBNs of millions of books in
34 languages take about 2 GB; most calls take well under a millisecond.

```sh
cargo add bookinfo --features offline
```

```rust,ignore
use bookinfo::{Options, offline::{Downloader, Library}};

let downloader = Downloader::new().with_facts();
downloader.with_progress(|done, size| println!("{done} of {size}")).download("books")?;

let library = Library::open("books")?.with_data("books")?;
for book in library.search("dune", Options::default())?.results {
    println!("{:?} {}", book.year, book.title);
}
```

- `download` fetches the newest catalogue in parts, several at once, continues where it was
  interrupted and checks the checksum. Run it again to update.
- `with_facts` adds researched facts like awards, characters and page counts, which
  `with_data` loads. `with_data` also reads texts translated later, if you have them.
- `Library` has the calls of `Client` with the same options, answers and errors. Lists come
  as a `Page` with `results`, `more`, `next` and `total`, of any length you ask for; a search
  finds at most 2,500 books.
- Covers stay online: pass a book to `Client::cover_url`.

Building it needs a C compiler. On Unix the files are mapped into memory, so opening takes
about a millisecond; elsewhere they are read into memory.

## Errors

```rust,no_run
use bookinfo::{Client, Error};

match Client::new().isbn("0000000000") {
    Ok(book) => println!("{}", book.title),
    Err(Error::Api { status: 404, .. }) => println!("unknown ISBN"),
    Err(error) => eprintln!("{error}"),
}
```

Rate limits, outages and network failures are retried first. `Client::with_retries` and
`Client::with_timeout` change the defaults.

## License

MIT
