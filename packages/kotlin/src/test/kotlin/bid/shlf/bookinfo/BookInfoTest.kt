package bid.shlf.bookinfo

import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.runBlocking
import java.net.InetSocketAddress
import java.util.zip.GZIPOutputStream
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

private const val DUNE =
    """{"id": 5, "language": "en", "title": "Dune", "authors": [], "cover": true}"""

class BookInfoTest {
    private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
    private val paths = mutableListOf<String>()

    private fun serve(vararg replies: Pair<Int, String>): BookInfo {
        server.createContext("/") { exchange ->
            val (status, body) = replies[paths.size.coerceAtMost(replies.lastIndex)]
            paths += exchange.requestURI.toString()
            exchange.responseHeaders["Content-Encoding"] = "gzip"
            exchange.responseHeaders["Retry-After"] = "0"
            exchange.sendResponseHeaders(status, 0)
            GZIPOutputStream(exchange.responseBody).use { it.write(body.toByteArray()) }
        }
        server.start()
        return BookInfo("http://127.0.0.1:${server.address.port}/")
    }

    @AfterTest
    fun stop() = server.stop(0)

    @Test
    fun `calls build the documented url`() = runBlocking {
        val client = serve(200 to """{"results": []}""")

        client.search("dune", Filters(tag = "sci fi", yearTo = 1970, cover = false))
        client.works(listOf(1, 2))
        client.catalogue("de", sort = Sort.RATING, page = 2)
        client.authorWorks(7, Filters(yearFrom = 1960), language = "de", cursor = 2500)
        client.findFacts("wikidata", Kind.AUTHOR, "Q1")
        client.isbns(listOf("0441172717"))
        assertFailsWith<BookInfoException> { client.tag("sci fi") }
        assertFailsWith<BookInfoException> { client.checkIsbn("0-306/40615 2") }
        assertFailsWith<BookInfoException> { client.facts(Kind.SERIES, 5) }
        assertFailsWith<BookInfoException> { client.facts(Kind.WORK, 5, "goodreads") }

        val expected = listOf(
            "/search?q=dune&tag=sci+fi&year_to=1970&cover=false",
            "/works?ids=1%2C2",
            "/catalogue/de?sort=rating&page=2",
            "/authors/7/works?year_from=1960&language=de&cursor=2500",
            "/facts/find?site=wikidata&kind=author&id=Q1",
            "/isbn?isbns=0441172717",
            "/tags/sci%20fi",
            "/isbn/0-306%2F40615%202/check",
            "/facts/series/5",
            "/facts/works/5?site=goodreads",
        )
        assertEquals(expected.map { "/api/v1$it" }, paths)
    }

    @Test
    fun `addresses name their language`() = runBlocking {
        val client = BookInfo()
        val book = serve(200 to DUNE).random()

        assertEquals("https://shlf.bid/book/5/en", client.bookUrl(book))
        assertEquals("https://shlf.bid/book/5/en/640.avif", client.coverUrl(book, 640))
        assertNull(client.coverUrl(book.copy(cover = false)))
        assertEquals("https://shlf.bid/author/7/de", client.authorUrl(7, "de"))
        assertEquals("https://shlf.bid/series/5/en", client.seriesUrl(5))
        assertNull(client.photoUrl(AuthorHit(7, "Frank Herbert", 20)))
    }

    @Test
    fun `missing fields are null or empty and new ones ignored`() = runBlocking {
        val body = DUNE.dropLast(1) +
            """, "original_title": "Dune", "editions": [{"isbn": "1"}], "new": 1}"""
        val work = serve(200 to body).work(5)

        assertEquals("Dune", work.originalTitle)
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
        val client = serve(503 to "", 429 to "", 200 to """{"languages": []}""")

        assertTrue(client.languages().isEmpty())
        assertEquals(3, paths.size)
    }

    @Test
    fun `unreachable servers are network errors`() = runBlocking {
        val client = BookInfo("http://127.0.0.1:1", retries = 0)

        val error = assertFailsWith<BookInfoException> { client.languages() }

        assertEquals(0 to "network_error", error.status to error.code)
    }

    @Test
    fun `the real api matches the models`() = runBlocking {
        val address = System.getenv("BOOKINFO_LIVE") ?: return@runBlocking
        val client = BookInfo(address)

        val book = client.isbn("978-0-7475-3269-9")
        val work = client.work(book.id)
        val author = client.author(work.authors.first().id)
        val record = client.facts(Kind.AUTHOR, author.id).records.first()

        assertEquals("J. K. Rowling", author.name)
        assertNotNull(client.photoUrl(author))
        assertEquals(2, client.series(work.series!!.id).works[1].position)
        assertTrue(client.suggest("harry").isNotEmpty())
        assertTrue(client.tags().isNotEmpty() && client.languages().isNotEmpty())
        assertEquals("genre", client.tag("fantasy").category)
        assertTrue(client.findFacts(record.site, Kind.AUTHOR, record.id).isNotEmpty())
        assertEquals(1, client.suspects(limit = 1).results.size)
        assertEquals(1, client.similar(book.id, limit = 1).size)
        assertEquals(1, client.searchAuthors("tolkien", limit = 1).size)
        assertEquals(1, client.searchSeries("dune", limit = 1).size)
        assertTrue(client.checkIsbn("0-306-40615-2").valid)
    }
}
