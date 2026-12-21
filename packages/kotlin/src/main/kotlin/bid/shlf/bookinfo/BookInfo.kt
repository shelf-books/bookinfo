package bid.shlf.bookinfo

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNamingStrategy
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URI
import java.net.URLEncoder
import java.util.zip.GZIPInputStream
import kotlin.time.Duration
import kotlin.time.Duration.Companion.seconds

private const val VERSION = "1.0.0"
private const val MAX_RETRY_SECONDS = 30L
private val RETRY_STATUSES = setOf(0, 429, 502, 503, 504)

@OptIn(ExperimentalSerializationApi::class)
private val json = Json {
    ignoreUnknownKeys = true
    namingStrategy = JsonNamingStrategy.SnakeCase
}

/** Which books to return. [author] is an id, [tag] a slug from [BookInfo.tags]. */
data class Filters(
    val author: Int? = null,
    val tag: String? = null,
    val yearFrom: Int? = null,
    val yearTo: Int? = null,
    val cover: Boolean? = null,
)

enum class Sort { POPULAR, YEAR, NEWEST, TITLE, RATING }

/**
 * Client for the free book API of shlf.bid. It needs no API key.
 *
 * Every call throws a [BookInfoException] when it fails. Rate limits, outages and network
 * failures are tried again [retries] times. [timeout] is for connecting and for reading.
 *
 * A language is a catalogue code like `en`. `cursor`, the number of books to skip,
 * replaces `page`.
 */
class BookInfo(
    baseUrl: String = "https://shlf.bid",
    private val timeout: Duration = 10.seconds,
    private val retries: Int = 2,
) {
    private val baseUrl = baseUrl.trimEnd('/')

    /** Books by title, author or ISBN. */
    suspend fun search(
        query: String,
        filters: Filters = Filters(),
        language: String? = null,
        limit: Int? = null,
        page: Int? = null,
        cursor: Int? = null,
    ): List<Book> = books(
        "/search",
        "q" to query,
        *filters.parameters(),
        "language" to language,
        "limit" to limit,
        "page" to page,
        "cursor" to cursor,
    )

    /** Autocomplete for authors and books. */
    suspend fun suggest(query: String, language: String? = null): List<Suggestion> =
        get<Suggestions>("/suggest", "q" to query, "language" to language).suggestions

    /** Everything known about a book. */
    suspend fun work(id: Int, language: String? = null): Work =
        get("/works/$id", "language" to language)

    /** Up to 100 books, without unknown ids. */
    suspend fun works(ids: List<Int>, language: String? = null): List<Book> =
        books("/works", "ids" to ids.joinToString(","), "language" to language)

    /** Books like this one. */
    suspend fun similar(
        id: Int,
        language: String? = null,
        limit: Int? = null,
    ): List<Book> = books("/similar/$id", "language" to language, "limit" to limit)

    /** Books like all of these, up to 10. */
    suspend fun recommend(
        ids: List<Int>,
        language: String? = null,
        limit: Int? = null,
    ): List<Book> = books(
        "/recommend",
        "ids" to ids.joinToString(","),
        "language" to language,
        "limit" to limit,
    )

    /** A random popular book. */
    suspend fun random(filters: Filters = Filters(), language: String? = null): Book =
        get("/random", *filters.parameters(), "language" to language)

    /** The book behind an ISBN-10 or ISBN-13, dashes allowed. */
    suspend fun isbn(isbn: String): Book =
        get<IsbnMatch>("/isbn/${encodeSegment(isbn)}").book

    /** Up to 100 books by ISBN-13, without unknown and invalid ISBNs. */
    suspend fun isbns(isbns: List<String>): Map<String, Book> =
        get<Results<IsbnMatch>>("/isbn", "isbns" to isbns.joinToString(","))
            .results.associate { it.isbn to it.book }

    /** Validates any ISBN and converts between ISBN-10 and ISBN-13. */
    suspend fun checkIsbn(isbn: String): IsbnCheck =
        get("/isbn/${encodeSegment(isbn)}/check")

    suspend fun searchAuthors(query: String, limit: Int? = null): List<AuthorHit> =
        get<Results<AuthorHit>>("/authors", "q" to query, "limit" to limit).results

    suspend fun author(id: Int, language: String? = null): Author =
        get("/authors/$id", "language" to language)

    suspend fun authorWorks(
        id: Int,
        filters: Filters = Filters(),
        sort: Sort? = null,
        language: String? = null,
        limit: Int? = null,
        page: Int? = null,
        cursor: Int? = null,
    ): List<Book> = books(
        "/authors/$id/works",
        *filters.parameters(),
        "sort" to sort?.name?.lowercase(),
        "language" to language,
        "limit" to limit,
        "page" to page,
        "cursor" to cursor,
    )

    suspend fun searchSeries(
        query: String,
        language: String? = null,
        limit: Int? = null,
    ): List<SeriesHit> = get<Results<SeriesHit>>(
        "/series",
        "q" to query,
        "language" to language,
        "limit" to limit,
    ).results

    /** A series with its books in reading order. */
    suspend fun series(id: Int, language: String? = null): Series =
        get("/series/$id", "language" to language)

    /** The most read books of a language. */
    suspend fun catalogue(
        language: String,
        filters: Filters = Filters(),
        sort: Sort? = null,
        limit: Int? = null,
        page: Int? = null,
        cursor: Int? = null,
    ): List<Book> = books(
        "/catalogue/${encodeSegment(language)}",
        *filters.parameters(),
        "sort" to sort?.name?.lowercase(),
        "limit" to limit,
        "page" to page,
        "cursor" to cursor,
    )

    /** Every tag of a language with its number of books. */
    suspend fun tags(language: String? = null): List<CatalogueTag> =
        get<Tags>("/tags", "language" to language).tags

    /** The label of a tag and its number of books in every language. */
    suspend fun tag(slug: String): TagDetails = get("/tags/${encodeSegment(slug)}")

    suspend fun languages(): List<Language> = get<Languages>("/languages").languages

    /** What book websites state, or only one [site] like `goodreads`. */
    suspend fun facts(kind: Kind, id: Int, site: String? = null): Facts {
        val kinds = if (kind == Kind.SERIES) "series" else "${kind.parameter}s"
        return get("/facts/$kinds/$id", "site" to site)
    }

    /** The entries that a book website's own id belongs to. */
    suspend fun findFacts(site: String, kind: Kind, id: String): List<Facts> =
        get<Results<Facts>>(
            "/facts/find",
            "site" to site,
            "kind" to kind.parameter,
            "id" to id,
        ).results

    /** Entries whose facts look wrong. [cursor] is `next` of the previous answer. */
    suspend fun suspects(
        check: String? = null,
        kind: Kind? = null,
        limit: Int? = null,
        cursor: String? = null,
    ): Suspects = get(
        "/facts/suspects",
        "check" to check,
        "kind" to kind?.parameter,
        "limit" to limit,
        "cursor" to cursor,
    )

    fun bookUrl(book: BookEntry): String = "$baseUrl/book/${book.id}/${book.language}"

    fun authorUrl(id: Int, language: String = "en"): String =
        "$baseUrl/author/$id/$language"

    fun seriesUrl(id: Int, language: String = "en"): String =
        "$baseUrl/series/$id/$language"

    /** An AVIF image 160, 320 or 640 pixels wide, null for a book without a cover. */
    fun coverUrl(book: BookEntry, width: Int = 320): String? =
        if (book.cover) "${bookUrl(book)}/$width.avif" else null

    /** An AVIF image 96 or 192 pixels wide, null for an author without a photo. */
    fun photoUrl(author: AuthorEntry, width: Int = 192): String? =
        if (author.photo) "$baseUrl/author/${author.id}/$width.avif" else null

    private suspend fun books(
        path: String,
        vararg parameters: Pair<String, Any?>,
    ): List<Book> = get<Results<Book>>(path, *parameters).results

    private suspend inline fun <reified Answer> get(
        path: String,
        vararg parameters: Pair<String, Any?>,
    ): Answer {
        val query = parameters
            .filter { (_, value) -> value != null }
            .joinToString("&") { (name, value) -> "$name=${encode(value.toString())}" }
        val body = download("$baseUrl/api/v1$path?$query".trimEnd('?'))

        try {
            return json.decodeFromString(body)
        } catch (cause: SerializationException) {
            throw BookInfoException(200, "invalid_response", "$cause", cause = cause)
        }
    }

    private suspend fun download(url: String): String {
        repeat(retries) { attempt ->
            try {
                return request(url)
            } catch (error: BookInfoException) {
                if (error.status !in RETRY_STATUSES) throw error
                val pause = error.retryAfterSeconds ?: (1L shl attempt)
                delay(pause.coerceIn(0, MAX_RETRY_SECONDS).seconds)
            }
        }
        return request(url)
    }

    private suspend fun request(url: String): String = withContext(Dispatchers.IO) {
        val connection = URI(url).toURL().openConnection() as HttpURLConnection
        connection.connectTimeout = timeout.inWholeMilliseconds.toInt()
        connection.readTimeout = timeout.inWholeMilliseconds.toInt()
        connection.setRequestProperty("User-Agent", "bookinfo-kotlin/$VERSION")
        connection.setRequestProperty("Accept", "application/json")
        connection.setRequestProperty("Accept-Encoding", "gzip")

        try {
            val status = connection.responseCode
            if (status !in 200..299) throw errorOf(connection)
            connection.text()
        } catch (cause: IOException) {
            throw BookInfoException(0, "network_error", "$cause", cause = cause)
        }
    }
}

private fun Filters.parameters(): Array<Pair<String, Any?>> = arrayOf(
    "author" to author,
    "tag" to tag,
    "year_from" to yearFrom,
    "year_to" to yearTo,
    "cover" to cover,
)

private val Kind.parameter get() = name.lowercase()

private fun encode(text: String): String = URLEncoder.encode(text, "UTF-8")

private fun encodeSegment(text: String): String = encode(text).replace("+", "%20")

private fun HttpURLConnection.text(): String {
    val body = (if (responseCode < 400) inputStream else errorStream) ?: return ""
    val plain = if (contentEncoding == "gzip") GZIPInputStream(body) else body
    return plain.bufferedReader().use { it.readText() }
}

private fun errorOf(connection: HttpURLConnection): BookInfoException {
    val status = connection.responseCode
    val retryAfter = connection.getHeaderField("Retry-After")?.toLongOrNull()
    val failure = try {
        json.decodeFromString<FailedAnswer>(connection.text()).error
    } catch (_: SerializationException) {
        Failure()
    }
    val message = failure.message ?: "HTTP $status"
    return BookInfoException(status, failure.code ?: "http_error", message, retryAfter)
}
