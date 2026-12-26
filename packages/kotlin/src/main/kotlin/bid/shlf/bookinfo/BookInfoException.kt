// Copyright the bookinfo contributors
// SPDX-License-Identifier: MIT

package bid.shlf.bookinfo

/**
 * A failed request, with the HTTP [status] and the API's [code], like `not_found`.
 * The status is 0 when no answer arrived. Then [cause] is the original `IOException`.
 */
class BookInfoException(
    val status: Int,
    val code: String,
    message: String,
    val retryAfterSeconds: Long? = null,
    cause: Throwable? = null,
) : Exception(message, cause)
