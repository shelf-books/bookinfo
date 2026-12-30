// Copyright the bookinfo contributors
// SPDX-License-Identifier: MIT

package bid.shlf.bookinfo

import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.TimeoutCancellationException
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import java.io.IOException
import java.net.InetSocketAddress
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.zip.GZIPOutputStream
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertSame
import kotlin.test.assertTrue

private const val BOOK =
    """{"id": 5, "language": "en", "title": "Glass Tide", "authors": [], "cover": true}"""

class BookInfoTest {
    private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
    private val address = "http://127.0.0.1:${server.address.port}/"
    private val paths = mutableListOf<String>()

    private fun serve(
        vararg replies: Pair<Int, String>,
        http: Http = JavaHttp,
    ): BookInfo {
        server.createContext("/") { exchange ->
            val (status, body) = replies[paths.size.coerceAtMost(replies.lastIndex)]
            paths += exchange.requestURI.toString()
            exchange.responseHeaders["Content-Encoding"] = "gzip"
            exchange.responseHeaders["Retry-After"] = "0"
            exchange.sendResponseHeaders(status, 0)
            GZIPOutputStream(exchange.responseBody).use { it.write(body.toByteArray()) }
        }
        server.start()
        return BookInfo(http, address)
    }

    @AfterTest
    fun stop() = server.stop(0)

    @Test
    fun `calls build the documented url`() = runBlocking {
        val client = serve(200 to """{"results": [], "missing": []}""")

        client.search("glass tide", Filters(tag = "sci fi", yearTo = 1970, cover = false))
        client.works(listOf(1, 2))
        client.catalogue("de", sort = Sort.RATING, page = 2)
        client.authorWorks(7, Filters(yearFrom = 1960), language = "de", cursor = 2500)
        client.findFacts("wikidata", Kind.AUTHOR, "Q1")
        client.isbns(listOf("0441172717"))
        client.tag("sci fi")
        client.similar(4, limit = 3)
        client.findWorks("ol:OL1W")
        client.editions(5, language = "de", cursor = 20)
        client.authors(listOf(1, 2))
        client.findAuthors("ol:OL1A")
        assertFalse(client.checkIsbn("0-306/40615 2").valid)
        assertFailsWith<BookInfoException> { client.random() }
        assertFailsWith<BookInfoException> { client.changes(1766500000, limit = 250) }
        assertFailsWith<BookInfoException> { client.facts(Kind.SERIES, 5) }
        assertFailsWith<BookInfoException> { client.facts(Kind.WORK, 5, "goodreads") }

        val expected = listOf(
            "/search?q=glass%20tide&tag=sci%20fi&year_to=1970&cover=false",
            "/works?ids=1%2C2",
            "/search?q=&sort=rating&language=de&page=2",
            "/authors/7/works?year_from=1960&language=de&cursor=2500",
            "/facts?site=wikidata&kind=author&id=Q1",
            "/isbn?isbns=0441172717",
            "/tags?slug=sci%20fi",
            "/recommend?ids=4&limit=3",
            "/works?record=ol%3AOL1W",
            "/works/5/editions?language=de&cursor=20",
            "/authors?ids=1%2C2",
            "/authors?record=ol%3AOL1A",
            "/isbn?isbns=0-306%2F40615%202",
            "/search?q=&sort=random&limit=1",
            "/changes?since=1766500000&limit=250",
            "/facts/series/5",
            "/facts/work/5?site=goodreads",
        )
        assertEquals(expected.map { "/api/v1$it" }, paths)
    }

    @Test
    fun `addresses name their language`() = runBlocking {
        val client = BookInfo()
        val book = serve(200 to """{"results": [$BOOK]}""").random()

        assertEquals("https://shlf.bid/book/5/en", client.bookUrl(book))
        assertEquals("https://shlf.bid/book/5/en/640.avif", client.coverUrl(book, 640))
        assertNull(client.coverUrl(book.copy(cover = false)))
        assertEquals(
            "https://shlf.bid/api/v1/isbn/0-441%2F1/cover?width=640",
            client.isbnCoverUrl("0-441/1", 640),
        )
        assertEquals("https://shlf.bid/author/7/de", client.authorUrl(7, "de"))
        assertEquals("https://shlf.bid/series/5/en", client.seriesUrl(5))
        assertNull(client.photoUrl(AuthorHit(7, "Mara Quill", 20)))
    }

    @Test
    fun `isbns are checked and converted`() = runBlocking {
        val forms = """{"isbn": "9780306406157", "isbn10": "0306406152"}"""
        val client = serve(200 to """{"results": [], "missing": [$forms]}""")

        val expected = IsbnCheck(true, "9780306406157", "0306406152")
        assertEquals(expected, client.checkIsbn("0-306-40615-2"))
    }

    @Test
    fun `missing fields are null or empty and new ones ignored`() = runBlocking {
        val body = BOOK.dropLast(1) +
            """, "original_title": "Glastid", "pages": "320",
                "editions": [{"isbn": 1, "formats": null}], "new": {"a": [1]}}"""
        val work = serve(200 to body).work(5)

        assertEquals("Glastid", work.originalTitle)
        assertEquals(320, work.pages)
        assertEquals("1", work.editions.single().isbn)
        assertNull(work.year)
        assertTrue(work.awards.isEmpty() && work.editions.single().formats.isEmpty())
    }

    @Test
    fun `failures carry status and code`() = runBlocking {
        val missing = """{"error": {"code": "not_found", "message": "nope"}}"""
        val client = serve(404 to missing, 400 to "<html>", 200 to "<html>")

        val errors = List(3) { assertFailsWith<BookInfoException> { client.languages() } }

        val codes = listOf("not_found", "http_error", "invalid_response")
        assertEquals(listOf(404, 400, 200), errors.map { it.status })
        assertEquals(codes, errors.map { it.code })
        assertEquals("nope", errors.first().message)
    }

    @Test
    fun `temporary failures are retried`() = runBlocking {
        val client = serve(503 to "", 429 to "", 200 to """{"results": []}""")

        assertTrue(client.languages().isEmpty())
        assertEquals(3, paths.size)
    }

    @Test
    fun `lost connections are retried`() = runBlocking {
        var attempts = 0
        val http = Http { url, headers ->
            attempts++
            JavaHttp.get(url, headers)
        }
        val client = BookInfo(http, "http://127.0.0.1:1", retries = 1)

        val error = assertFailsWith<BookInfoException> { client.languages() }

        assertEquals(0 to "network_error", error.status to error.code)
        assertEquals(2, attempts)
    }

    @Test
    fun `failures of the own client are reported at once`() = runBlocking {
        val offline = IOException("offline")
        var attempts = 0
        val http = Http { _, _ ->
            attempts++
            throw offline
        }
        val client = serve(200 to BOOK, http = http)

        val error = assertFailsWith<BookInfoException> { client.work(5) }

        assertSame(offline, error.cause)
        assertEquals(1, attempts)
        assertTrue(paths.isEmpty())
    }

    @Test
    fun `the own client sets the user agent`() = runBlocking {
        val agents = mutableListOf<String>()
        server.createContext("/") { exchange ->
            agents += exchange.requestHeaders["User-Agent"].orEmpty()
            exchange.sendResponseHeaders(404, -1)
        }
        server.start()
        val http = Http { url, headers ->
            JavaHttp.get(url, headers + ("User-Agent" to "App"))
        }

        listOf(BookInfo(http, address), BookInfo(baseUrl = address)).forEach { client ->
            assertFailsWith<BookInfoException> { client.languages() }
        }

        assertEquals(listOf("App", "bookinfo-kotlin/3.1.0"), agents)
    }

    @Test
    fun `cancelling stops the call before and while it is answered`() = runBlocking {
        val asked = CountDownLatch(2)
        val stop = CountDownLatch(1)
        val closed = CountDownLatch(1)
        server.executor = Executors.newCachedThreadPool()
        server.createContext("/api/v1/languages") {
            asked.countDown()
            stop.await()
        }
        server.createContext("/api/v1/search") { exchange ->
            exchange.sendResponseHeaders(200, 0)
            asked.countDown()
            val failure = runCatching {
                while (stop.count > 0) {
                    exchange.responseBody.write(ByteArray(1024) { ' '.code.toByte() })
                    exchange.responseBody.flush()
                    Thread.sleep(5)
                }
            }
            if (failure.isFailure) closed.countDown()
        }
        server.start()
        val client = BookInfo(baseUrl = address)

        val calls = listOf<suspend () -> Any>({ client.languages() }, { client.random() })
        calls.forEach { call ->
            assertFailsWith<TimeoutCancellationException> { withTimeout(500) { call() } }
        }

        assertTrue(asked.await(2, TimeUnit.SECONDS))
        assertTrue(closed.await(5, TimeUnit.SECONDS))
        stop.countDown()
    }

    @Test
    fun `the real api matches the models`() = runBlocking {
        val address = System.getenv("BOOKINFO_LIVE") ?: return@runBlocking
        val client = BookInfo(baseUrl = address)

        val book = client.isbn("978-0-7475-3269-9")
        val work = client.work(book.id)
        val author = client.author(work.authors.first().id)
        val record = client.facts(Kind.AUTHOR, author.id).records.first()

        assertEquals("J. K. Rowling", author.name)
        assertNotNull(client.photoUrl(author))
        assertEquals(2, client.series(work.series!!.id).works[1].position)
        assertTrue(client.suggest("harry").isNotEmpty())
        assertTrue(client.tags().isNotEmpty() && client.languages().isNotEmpty())
        assertEquals("genre", client.tag("fantasy").first().category)
        assertEquals(82563, client.findWorks("ol:OL82563W").single().id)
        assertEquals(2, client.editions(work.id, limit = 2).size)
        assertTrue(client.random(Filters(tag = "fantasy")).title.isNotEmpty())
        assertTrue(client.changes(0).catalogue.isNotEmpty())
        assertTrue(client.findFacts(record.site, Kind.AUTHOR, record.id).isNotEmpty())
        assertEquals(1, client.suspects(limit = 1).results.size)
        assertEquals(1, client.similar(book.id, limit = 1).size)
        assertEquals(1, client.searchAuthors("tolkien", limit = 1).size)
        assertEquals(1, client.searchSeries("dune", limit = 1).size)
        assertTrue(client.checkIsbn("0-306-40615-2").valid)
    }
}
