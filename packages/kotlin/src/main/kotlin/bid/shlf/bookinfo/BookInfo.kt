package bid.shlf.bookinfo

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNamingStrategy
import okhttp3.Call
import okhttp3.Callback
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import java.io.IOException
import java.net.SocketException
import java.net.URLEncoder
import kotlin.coroutines.resumeWithException
import kotlin.time.Duration.Companion.seconds

private const val VERSION = "1.0.0"
private const val MAX_RETRY_SECONDS = 30L
private val RETRY_STATUSES = setOf(429, 502, 503, 504)

@OptIn(ExperimentalSerializationApi::class)
private val json = Json {
    ignoreUnknownKeys = true
    coerceInputValues = true
    isLenient = true
    namingStrategy = JsonNamingStrategy.SnakeCase
}

/**
 * Which books to return. [author] is an id, [tag] a slug from [BookInfo.tags]. Several slugs
 * with commas must all fit, a `-` leaves books out: `ghosts,-romance`.
 */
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
 * Every request goes through [client], with its interceptors, timeouts and cache.
 *
 * Every call throws a [BookInfoException] when it fails and is safe on the main thread.
 * Rate limits, outages and lost connections are tried again [retries] times.
 *
 * A language is a catalogue code like `en`. `cursor`, the number of books to skip,
 * replaces `page`.
 */
class BookInfo(
    private val client: OkHttpClient = OkHttpClient(),
    baseUrl: String = "https://shlf.bid",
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
    ): Answer = withContext(Dispatchers.Default) {
        val body = download(requestFor(path, parameters))

        try {
            json.decodeFromString<Answer>(body)
        } catch (cause: SerializationException) {
            throw BookInfoException(200, "invalid_response", "$cause", cause = cause)
        }
    }

    private fun requestFor(
        path: String,
        parameters: Array<out Pair<String, Any?>>,
    ): Request {
        val url = "$baseUrl/api/v1$path".toHttpUrl().newBuilder()
        parameters.forEach { (name, value) ->
            if (value != null) url.addQueryParameter(name, value.toString())
        }

        return Request.Builder()
            .url(url.build())
            .header("User-Agent", "bookinfo-kotlin/$VERSION")
            .header("Accept", "application/json")
            .build()
    }

    private suspend fun download(request: Request): String {
        repeat(retries) { attempt ->
            try {
                return client.newCall(request).download()
            } catch (error: BookInfoException) {
                if (!error.isTemporary) throw error
                val pause = error.retryAfterSeconds ?: (1L shl attempt)
                delay(pause.coerceIn(0, MAX_RETRY_SECONDS).seconds)
            }
        }
        return client.newCall(request).download()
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

private val BookInfoException.isTemporary
    get() = status in RETRY_STATUSES || cause is SocketException

private fun encodeSegment(text: String): String =
    URLEncoder.encode(text, "UTF-8").replace("+", "%20")

private suspend fun Call.download() = suspendCancellableCoroutine { continuation ->
    continuation.invokeOnCancellation { cancel() }
    enqueue(object : Callback {
        override fun onFailure(call: Call, e: IOException) =
            continuation.resumeWithException(networkError(e))

        override fun onResponse(call: Call, response: Response) =
            continuation.resumeWith(runCatching { response.use { it.text() } })
    })
}

private fun Response.text(): String {
    val text = try {
        body.string()
    } catch (cause: IOException) {
        throw networkError(cause)
    }
    if (isSuccessful) return text

    val failure = try {
        json.decodeFromString<FailedAnswer>(text).error
    } catch (_: SerializationException) {
        Failure()
    }
    val message = failure.message ?: "HTTP $code"
    val retryAfter = header("Retry-After")?.toLongOrNull()
    throw BookInfoException(code, failure.code ?: "http_error", message, retryAfter)
}

private fun networkError(cause: IOException) =
    BookInfoException(0, "network_error", "$cause", cause = cause)
