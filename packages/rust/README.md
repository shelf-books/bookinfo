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

There are calls for works, editions, similar books, recommendations, authors, series, ISBNs,
ids of other sites, tags, languages, changes and the facts book websites state, and for the addresses of pages, covers and
photos, see the [reference](https://docs.rs/bookinfo). Pass `Options::default()` for no
options. `cursor`, the number of books to skip, replaces `page` and goes past the first
2,500 books of a list.

The client blocks and needs no async runtime. From async code, call it in
`tokio::task::spawn_blocking` or its like.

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

## Upgrading from 2

- `works` is `work_count` on `AuthorHit`, `CatalogueTag` and `Language`, and
  `Language::code` is `Language::language`.
- `tag` returns the tag of every language as a `Vec<CatalogueTag>`.
- `identifiers` is gone, use `records`. `Edition::price` is gone, use `list_price`.

## Upgrading from 1

The feature `offline` is gone. Everything else works as in 2.

## License

MIT
