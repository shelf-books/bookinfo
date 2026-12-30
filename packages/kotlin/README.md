# bookinfo for Kotlin

Look up books from Kotlin and Android: millions of books and authors with series, ISBNs,
editions, descriptions, ratings, covers and similar books. Free, no API key.

```kotlin
dependencies {
    implementation("bid.shlf:bookinfo:3.1.0")
}
```

```kotlin
import bid.shlf.bookinfo.BookInfo
import bid.shlf.bookinfo.Filters

suspend fun main() {
    val client = BookInfo()

    val book = client.isbn("978-0-7475-3269-9")
    println("${book.title} ${book.stats?.rating} ${client.coverUrl(book, 640)}")

    val filters = Filters(tag = "science-fiction", yearTo = 1970)
    client.search("dune", filters, limit = 5).forEach { println("${it.year} ${it.title}") }
}
```

It runs on Java 11 and Android 8 or newer, and needs the `INTERNET` permission on Android.
It builds only on `kotlinx-coroutines-core` and `kotlinx-serialization-json`.

Calls are safe on the main thread, and cancelling the coroutine cancels the request.

## Your own HTTP client

Requests use the client that Java and Android bring. Pass a function to use the one of your
app, with its timeouts, cache and proxy, here OkHttp:

```kotlin
val client = BookInfo({ url, headers ->
    val request = Request.Builder().url(url).headers(headers.toHeaders()).build()
    http.newCall(request).executeAsync().use { response ->
        val retryAfter = response.header("Retry-After")?.toLongOrNull()
        Answer(response.code, response.body.string(), retryAfter)
    }
})
```

## Calls

```kotlin
client.work(82563, language = "de") // everything known about a book
client.works(listOf(82563, 82537)) // up to 100 books at once
client.similar(82563)
client.recommend(listOf(82563, 27482)) // books like all of these, up to 10
client.random(Filters(tag = "fantasy", cover = true))
client.editions(82563, language = "de", limit = 50) // page by page
client.findWorks("ol:OL82563W") // books behind an id of another site
client.search("lighthouse", Filters(tag = "ghosts,-romance")) // all of these, none of those

client.catalogue("en", Filters(tag = "fantasy"), Sort.RATING) // most read books
client.suggest("tolk") // autocomplete: authors and books
client.tags()
client.tag("fantasy") // the tag in every language, with label and book count
client.languages()
client.changes(1766500000).results // what readers corrected since then

client.isbns(listOf("9780747532699")) // map of ISBN-13 to book, known ones only
client.checkIsbn("0-306-40615-2").isbn13 // 9780306406157

val author = client.searchAuthors("tolkien").first()
client.author(author.id) // bio, life dates, awards, links
client.authorWorks(author.id, sort = Sort.YEAR)
client.authors(listOf(23919, 79034)) // up to 100 authors at once

val series = client.searchSeries("discworld", language = "en").first()
client.series(series.id).works.forEach { println(it.title) }

client.facts(Kind.WORK, 82563, site = "goodreads") // what book websites state
client.findFacts("wikidata", Kind.AUTHOR, "Q34660") // entries behind a site's own id
client.suspects(check = "birth_dates") // entries whose facts look wrong

client.bookUrl(book) // pages on shlf.bid, also authorUrl and seriesUrl
client.isbnCoverUrl("9780747532699") // redirects to the cover, 404 without one
```

`limit` is up to 250 books per `page`. `cursor`, the number of books to skip, replaces `page`
and goes past the first 2,500 in `catalogue`, `authorWorks`, `editions` and `changes`. Unknown
values are `null`, unknown lists are empty.

## Errors

```kotlin
try {
    client.isbn("9780000000002")
} catch (error: BookInfoException) {
    if (error.code == "not_found") println("No such book")
}
```

The status is 0 when no answer arrived, and `cause` is then the original `IOException`,
also one thrown by your own client. Rate limits, outages and lost connections are retried
twice, `BookInfo(retries = 5)` changes that. Other failures, like timeouts, are reported
at once.

## Upgrading from 2

`BookInfo` takes a function instead of an `OkHttpClient`, see
[Your own HTTP client](#your-own-http-client). Without one, nothing changes.

## Upgrading from 1

- `works` is `workCount` on `AuthorHit`, `CatalogueTag` and `Language`, and `Language.code` is
  `Language.language`.
- `tag` returns a list with the tag of every language.

## License

MIT
