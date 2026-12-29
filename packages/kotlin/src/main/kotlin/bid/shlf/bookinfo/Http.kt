// Copyright the bookinfo contributors
// SPDX-License-Identifier: MIT

package bid.shlf.bookinfo

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.asExecutor
import kotlinx.coroutines.suspendCancellableCoroutine
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URI
import java.util.zip.GZIPInputStream

private const val CONNECT_MILLIS = 10_000
private const val READ_MILLIS = 30_000

/** [retryAfterSeconds] is the header `Retry-After`. */
class Answer(val status: Int, val body: String, val retryAfterSeconds: Long? = null)

/** Sends the requests of [BookInfo], for example with the HTTP client of your app. */
fun interface Http {
    /**
     * Returns every answer, also failed ones. Throws an `IOException` when none arrives, a
     * `SocketException` if it is worth another try.
     */
    suspend fun get(url: String, headers: Map<String, String>): Answer
}

internal object JavaHttp : Http {
    private val executor = Dispatchers.IO.asExecutor()

    override suspend fun get(url: String, headers: Map<String, String>): Answer {
        val connection = URI(url).toURL().openConnection() as HttpURLConnection
        headers.forEach(connection::setRequestProperty)
        connection.setRequestProperty("Accept-Encoding", "gzip")
        connection.connectTimeout = CONNECT_MILLIS
        connection.readTimeout = READ_MILLIS

        return suspendCancellableCoroutine { continuation ->
            // Closing a connection can block, which the main thread must not.
            continuation.invokeOnCancellation {
                executor.execute(connection::disconnect)
            }
            executor.execute {
                continuation.resumeWith(runCatching { connection.answer() })
            }
        }
    }

    private fun HttpURLConnection.answer(): Answer {
        val status = responseCode
        val stream = if (status < 400) inputStream else errorStream
        val isZipped = contentEncoding == "gzip"
        val body = stream?.use { if (isZipped) GZIPInputStream(it).text() else it.text() }
        val retryAfter = getHeaderField("Retry-After")?.toLongOrNull()
        return Answer(status, body.orEmpty(), retryAfter)
    }

    private fun InputStream.text() = readBytes().decodeToString()
}
