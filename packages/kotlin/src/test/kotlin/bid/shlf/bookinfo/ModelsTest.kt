// Copyright the bookinfo contributors
// SPDX-License-Identifier: MIT

package bid.shlf.bookinfo

import kotlinx.coroutines.runBlocking
import okhttp3.OkHttpClient
import okhttp3.Protocol
import okhttp3.Response
import okhttp3.ResponseBody.Companion.toResponseBody
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

private const val BOOK_FIELDS =
    """"id": 5, "language": "en", "title": "Glass Tide", "subtitle": "A Novel",
        "authors": [{"id": 7, "name": "Mara Quill"}], "year": 1965, "cover": true,
        "stats": {"readers": 40, "ratings": 9, "rating": 4.5, "editions": 3}"""

class ModelsTest {
    private fun answering(body: String): BookInfo {
        val http = OkHttpClient.Builder().addInterceptor { chain ->
            Response.Builder()
                .request(chain.request())
                .protocol(Protocol.HTTP_1_1)
                .code(200)
                .message("OK")
                .body(body.toResponseBody())
                .build()
        }
        return BookInfo(http.build())
    }

    private fun assertIsGlassTide(book: BookEntry) = with(book) {
        assertEquals(listOf(5, "en", "Glass Tide"), listOf(id, language, title))
        assertEquals(listOf("A Novel", 1965, true), listOf(subtitle, year, cover))
        assertEquals(listOf(7 to "Mara Quill"), authors.map { it.id to it.name })
        val numbers = stats!!.run { listOf(readers, ratings, rating, editions) }
        assertEquals(listOf(40, 9, 4.5, 3), numbers)
    }

    @Test
    fun `lists hold whole books`() = runBlocking {
        val client = answering("""{"results": [{$BOOK_FIELDS}]}""")

        assertIsGlassTide(client.search("glass").single())
        assertIsGlassTide(client.recommend(listOf(4)).single())
    }

    @Test
    fun `isbns lead to their books`() = runBlocking {
        val match = """{"isbn": "9780306406157", "book": {$BOOK_FIELDS}}"""

        assertIsGlassTide(answering(match).isbn("9780306406157"))
        val books = answering("""{"results": [$match]}""").isbns(listOf("0306406152"))
        assertIsGlassTide(books.getValue("9780306406157"))
    }

    @Test
    fun `works hold their texts and origin`() = runBlocking {
        val body = """{$BOOK_FIELDS,
            "languages": [{"language": "sv", "title": "Glastid"}],
            "description": {"language": "en", "text": "A tide."}, "translated": true,
            "descriptions": [{"language": "sv", "text": "En tid."}],
            "titles": [{"language": "sv", "text": "Glastid"}],
            "original_title": "Glastid", "original_language": "sv",
            "first_published": 1964, "translators": ["Ada Fen"],
            "contributors": [{"role": "illustrator", "name": "Bo Lind"}],
            "tags": [{"slug": "fantasy", "label": "Fantasy"}],
            "series": {"id": 3, "name": "Tides", "position": 2, "previous": 4, "next": 6}}"""

        val work = answering(body).work(5)

        assertIsGlassTide(work)
        with(work) {
            val swedish = languages.single().run { language to title }
            assertEquals("sv" to "Glastid", swedish)
            assertEquals("en" to "A tide.", description?.run { language to text })
            assertTrue(translated)
            assertEquals("En tid.", descriptions.single().text)
            assertEquals("Glastid", titles.single().text)
            assertEquals("Glastid" to "sv", originalTitle to originalLanguage)
            assertEquals(1964, firstPublished)
            assertEquals(listOf("Ada Fen"), translators)
            val people = contributors.map { it.role to it.name }
            assertEquals(listOf("illustrator" to "Bo Lind"), people)
            assertEquals(listOf("fantasy" to "Fantasy"), tags.map { it.slug to it.label })
            val place = series!!.run { listOf(id, name, position, previous, next) }
            assertEquals(listOf(3, "Tides", 2, 4, 6), place)
        }
    }

    @Test
    fun `works hold their contents and links`() = runBlocking {
        val body = """{$BOOK_FIELDS, "isbns": ["9780306406157"],
            "records": [{"source": "ol", "id": "OL5W", "url": "https://ol.example/5"}],
            "form": "novel", "audience": "adult", "pages": 320, "words": 90000,
            "narration": "first person", "pace": "slow", "settings": ["Harbour"],
            "periods": ["future"], "characters": ["Ines"], "content_notes": ["storms"],
            "adaptations": [{"title": "Tide", "medium": "film", "year": 1980}],
            "related": [{"title": "Low Tide", "relation": "sequel"}],
            "awards": [{"name": "Shell Prize", "result": "won", "year": 1966}],
            "links": [{"label": "Fan page", "url": "https://fan.example"}],
            "buy": [{"store": "Shop", "country": "US", "url": "https://shop.example",
                "price": {"amount": "9.99", "currency": "USD", "date": "2026-12-01"}}]}"""

        with(answering(body).work(5)) {
            assertEquals(listOf("9780306406157"), isbns)
            val record = records.single().run { listOf(source, id, url) }
            assertEquals(listOf("ol", "OL5W", "https://ol.example/5"), record)
            assertEquals(listOf("novel", "adult"), listOf(form, audience))
            assertEquals(listOf(320, 90000), listOf(pages, words))
            assertEquals(listOf("first person", "slow"), listOf(narration, pace))
            assertEquals(listOf("Harbour", "future"), settings + periods)
            assertEquals(listOf("Ines", "storms"), characters + contentNotes)
            val film = adaptations.single().run { listOf(title, medium, year) }
            assertEquals(listOf("Tide", "film", 1980), film)
            val sequel = related.single().run { title to relation }
            assertEquals("Low Tide" to "sequel", sequel)
            val award = awards.single().run { listOf(name, result, year) }
            assertEquals(listOf("Shell Prize", "won", 1966), award)
            val link = links.single().run { label to url }
            assertEquals("Fan page" to "https://fan.example", link)
            val offer = buy.single()
            val shop = offer.run { listOf(store, country, url) }
            assertEquals(listOf("Shop", "US", "https://shop.example"), shop)
            val price = offer.price!!.run { listOf(amount, currency, date) }
            assertEquals(listOf("9.99", "USD", "2026-12-01"), price)
        }
    }

    @Test
    fun `editions hold their details`() = runBlocking {
        val body = """{"results": [{"isbn": "9780306406157", "year": 1970,
            "publisher": "Pier", "formats": ["audiobook"], "pages": 300, "language": "en",
            "translator": "Ada Fen", "narrator": "Cy Moor", "cover": 12,
            "list_price": {"amount": "12.50", "currency": "EUR"},
            "identifier": "bnb:1"}]}"""

        with(answering(body).editions(5).single()) {
            assertEquals(listOf("9780306406157", 1970), listOf(isbn, year))
            assertEquals(listOf("Pier", "en"), listOf(publisher, language))
            assertEquals(listOf("audiobook"), formats)
            assertEquals(listOf(300, 12), listOf(pages, cover))
            assertEquals("Ada Fen" to "Cy Moor", translator to narrator)
            assertEquals("12.50" to "EUR", listPrice?.run { amount to currency })
            assertEquals("bnb:1", identifier)
        }
    }

    @Test
    fun `authors hold their life and work`() = runBlocking {
        val body = """{"id": 7, "name": "Mara Quill", "work_count": 20,
            "names": ["M. Quill"], "legal_name": "Mara Ann Quill",
            "born": 1920, "died": 1986, "birth_date": "1920-10-08",
            "death_date": "1986-02-11", "birthplace": "Port", "deathplace": "Bay",
            "bio": "A writer.", "translated": true,
            "bios": [{"language": "sv", "text": "En författare."}], "photo": true,
            "records": [{"source": "viaf", "id": "1"}], "nationality": ["Sweden"],
            "occupations": ["writer"], "education": ["Harbour School"],
            "writing_languages": ["sv"], "influences": ["Ada Fen"],
            "movements": ["Tidalism"], "awards": [{"name": "Shell Prize"}],
            "links": [{"label": "Home", "url": "https://quill.example"}]}"""
        val client = answering(body)

        val author = client.author(7)

        assertEquals("https://shlf.bid/author/7/192.avif", client.photoUrl(author))
        with(author) {
            assertEquals(listOf(7, "Mara Quill", 20), listOf(id, name, workCount))
            assertEquals(listOf("M. Quill"), names)
            assertEquals("Mara Ann Quill", legalName)
            assertEquals(1920 to 1986, born to died)
            assertEquals("1920-10-08" to "1986-02-11", birthDate to deathDate)
            assertEquals("Port" to "Bay", birthplace to deathplace)
            assertEquals("A writer.", bio)
            assertTrue(translated)
            assertEquals("sv", bios.single().language)
            assertNull(records.single().url)
            assertEquals(listOf("Sweden", "writer"), nationality + occupations)
            assertEquals(listOf("Harbour School", "sv"), education + writingLanguages)
            assertEquals(listOf("Ada Fen", "Tidalism"), influences + movements)
            assertNull(awards.single().year)
            assertEquals("Home", links.single().label)
        }
    }

    @Test
    fun `searches find authors, series and suggestions`() = runBlocking {
        val authorBody = """{"id": 7, "name": "Mara Quill", "work_count": 20,
            "born": 1920}"""
        val seriesBody = """{"id": 3, "name": "Tides", "language": "en", "volumes": 6}"""
        val suggestionBody = """{"kind": "work", "id": 5, "label": "Glass Tide",
            "language": "en", "author": "Mara Quill", "year": 1965}"""

        val authorClient = answering("""{"results": [$authorBody]}""")
        with(authorClient.searchAuthors("quill").single()) {
            assertEquals(listOf(7, "Mara Quill"), listOf(id, name))
            assertEquals(listOf(20, 1920), listOf(workCount, born))
        }
        val seriesClient = answering("""{"results": [$seriesBody]}""")
        with(seriesClient.searchSeries("tides").single()) {
            assertEquals(listOf(3, "Tides", "en", 6), listOf(id, name, language, volumes))
        }
        with(answering("""{"results": [$suggestionBody]}""").suggest("gla").single()) {
            assertEquals(listOf(Kind.WORK, 5, "Glass Tide"), listOf(kind, id, label))
            assertEquals(listOf("en", "Mara Quill", 1965), listOf(language, author, year))
        }
    }

    @Test
    fun `series hold their volumes in order`() = runBlocking {
        val body = """{"id": 3, "name": "Tides", "language": "en",
            "works": [{$BOOK_FIELDS, "position": 2}]}"""

        with(answering(body).series(3)) {
            assertEquals(listOf(3, "Tides", "en"), listOf(id, name, language))
            assertEquals(2, works.single().position)
            assertIsGlassTide(works.single())
        }
    }

    @Test
    fun `tags and languages count their books`() = runBlocking {
        val tagBody = """{"slug": "fantasy", "label": "Fantasy", "category": "genre",
            "language": "en", "work_count": 9}"""
        val languageBody = """{"language": "sv", "name": "Swedish", "work_count": 8}"""

        with(answering("""{"results": [$tagBody]}""").tags("en").single()) {
            assertEquals(listOf("fantasy", "Fantasy"), listOf(slug, label))
            assertEquals(listOf("genre", "en", 9), listOf(category, language, workCount))
        }
        with(answering("""{"results": [$languageBody]}""").languages().single()) {
            assertEquals(listOf("sv", "Swedish", 8), listOf(language, name, workCount))
        }
    }

    @Test
    fun `changes and suspects continue at a cursor`() = runBlocking {
        val changes = """{"catalogue": "2026-12-26", "total": 4, "next": "2",
            "results": [{"kind": "author", "id": 7, "changed": 1797199798}]}"""
        val suspects = """{"checks": {"birth_dates": 4}, "total": 4, "next": "1",
            "results": [{"kind": "author", "id": 7, "check": "birth_dates",
                "detail": "1920 or 1921"}]}"""

        with(answering(changes).changes(0)) {
            assertEquals(listOf("2026-12-26", 4, "2"), listOf(catalogue, total, next))
            val change = results.single().run { listOf(kind, id, changed) }
            assertEquals(listOf(Kind.AUTHOR, 7, 1797199798L), change)
        }
        with(answering(suspects).suspects()) {
            assertEquals(mapOf("birth_dates" to 4), checks)
            assertEquals(4 to "1", total to next)
            val suspect = results.single().run { listOf(kind, id, check, detail) }
            assertEquals(listOf(Kind.AUTHOR, 7, "birth_dates", "1920 or 1921"), suspect)
        }
    }

    @Test
    fun `facts name their site`() = runBlocking {
        val body = """{"kind": "work", "id": 5, "records": [{"kind": "author",
            "site": "wikidata", "id": "Q1", "url": "https://wikidata.example/Q1",
            "fetched": 1798191595, "facts": [
                {"field": "name", "value": "Mara Quill", "detail": "en", "sites": 2}]}]}"""

        val facts = answering(body).facts(Kind.WORK, 5)

        assertEquals(Kind.WORK to 5, facts.kind to facts.id)
        with(facts.records.single()) {
            assertEquals(listOf(Kind.AUTHOR, "wikidata", "Q1"), listOf(kind, site, id))
            assertEquals("https://wikidata.example/Q1" to 1798191595L, url to fetched)
            val fact = this.facts.single().run { listOf(field, value, detail, sites) }
            assertEquals(listOf("name", "Mara Quill", "en", 2), fact)
        }
    }
}
