// Copyright the bookinfo contributors
// SPDX-License-Identifier: MIT

package bid.shlf.bookinfo

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** A book that has a page, and an image if [cover] is true. */
interface BookEntry {
    val id: Int
    val language: String
    val title: String
    val subtitle: String?
    val authors: List<AuthorRef>
    val year: Int?
    val cover: Boolean
    val stats: Stats?
}

/** An author that has a page, and an image if [photo] is true. */
interface AuthorEntry {
    val id: Int
    val name: String
    val photo: Boolean
}

@Serializable
enum class Kind {
    @SerialName("work")
    WORK,

    @SerialName("author")
    AUTHOR,

    @SerialName("series")
    SERIES,
}

@Serializable
data class AuthorRef(val id: Int, val name: String)

/** [rating] is an average of 5, null without ratings. */
@Serializable
data class Stats(
    val readers: Int,
    val ratings: Int,
    val rating: Double? = null,
    val editions: Int,
)

@Serializable
data class Book(
    override val id: Int,
    override val language: String,
    override val title: String,
    override val subtitle: String? = null,
    override val authors: List<AuthorRef>,
    override val year: Int? = null,
    override val cover: Boolean = false,
    override val stats: Stats? = null,
) : BookEntry

@Serializable
data class Text(val language: String, val text: String)

@Serializable
data class Tag(val slug: String, val label: String)

@Serializable
data class CatalogueTag(
    val slug: String,
    val label: String,
    val category: String,
    val language: String,
    val workCount: Int,
)

@Serializable
data class Contributor(val role: String, val name: String)

@Serializable
data class Link(val label: String, val url: String)

@Serializable
data class Award(val name: String, val result: String? = null, val year: Int? = null)

@Serializable
data class Adaptation(
    val title: String,
    val medium: String? = null,
    val year: Int? = null,
)

@Serializable
data class RelatedWork(val title: String, val relation: String? = null)

/** [previous] and [next] are the work ids of the volumes before and after. */
@Serializable
data class SeriesPlace(
    val id: Int,
    val name: String,
    val position: Int,
    val previous: Int? = null,
    val next: Int? = null,
)

/** A record in a library or database, like `ol`, `wikidata` or `viaf`. */
@Serializable
data class LibraryRecord(val source: String, val id: String, val url: String? = null)

@Serializable
data class Amount(val amount: String, val currency: String)

/** [cover] is an Open Library cover id. */
@Serializable
data class Edition(
    val isbn: String? = null,
    val year: Int? = null,
    val publisher: String? = null,
    val formats: List<String> = emptyList(),
    val pages: Int? = null,
    val language: String? = null,
    val translator: String? = null,
    val narrator: String? = null,
    val listPrice: Amount? = null,
    val cover: Int? = null,
    val identifier: String? = null,
)

@Serializable
data class Price(val amount: String, val currency: String, val date: String)

/** A store that sells the book, with the ISO 3166 code of its [country]. */
@Serializable
data class Offer(
    val store: String,
    val country: String? = null,
    val url: String,
    val price: Price? = null,
)

@Serializable
data class LanguageTitle(val language: String, val title: String)

/** Everything known about a book. [translated] is true for a machine translation. */
@Serializable
data class Work(
    override val id: Int,
    override val language: String,
    override val title: String,
    override val subtitle: String? = null,
    override val authors: List<AuthorRef>,
    override val year: Int? = null,
    override val cover: Boolean = false,
    override val stats: Stats? = null,
    val languages: List<LanguageTitle> = emptyList(),
    val description: Text? = null,
    val translated: Boolean = false,
    val descriptions: List<Text> = emptyList(),
    val titles: List<Text> = emptyList(),
    val originalTitle: String? = null,
    val originalLanguage: String? = null,
    val firstPublished: Int? = null,
    val tags: List<Tag> = emptyList(),
    val series: SeriesPlace? = null,
    val translators: List<String> = emptyList(),
    val contributors: List<Contributor> = emptyList(),
    val records: List<LibraryRecord> = emptyList(),
    val isbns: List<String> = emptyList(),
    val editions: List<Edition> = emptyList(),
    val form: String? = null,
    val audience: String? = null,
    val pages: Int? = null,
    val words: Int? = null,
    val narration: String? = null,
    val pace: String? = null,
    val settings: List<String> = emptyList(),
    val periods: List<String> = emptyList(),
    val characters: List<String> = emptyList(),
    val contentNotes: List<String> = emptyList(),
    val adaptations: List<Adaptation> = emptyList(),
    val related: List<RelatedWork> = emptyList(),
    val awards: List<Award> = emptyList(),
    val links: List<Link> = emptyList(),
    val buy: List<Offer> = emptyList(),
) : BookEntry

/** An author or a work. [language], [author] and [year] are only set for works. */
@Serializable
data class Suggestion(
    val kind: Kind,
    val id: Int,
    val label: String,
    val language: String? = null,
    val author: String? = null,
    val year: Int? = null,
)

@Serializable
data class IsbnCheck(
    val valid: Boolean,
    val isbn13: String? = null,
    val isbn10: String? = null,
)

@Serializable
data class SeriesHit(
    val id: Int,
    val name: String,
    val language: String,
    val volumes: Int,
)

@Serializable
data class Volume(
    override val id: Int,
    override val language: String,
    override val title: String,
    override val subtitle: String? = null,
    override val authors: List<AuthorRef>,
    override val year: Int? = null,
    override val cover: Boolean = false,
    override val stats: Stats? = null,
    val position: Int,
) : BookEntry

@Serializable
data class Series(
    val id: Int,
    val name: String,
    val language: String,
    val works: List<Volume>,
)

@Serializable
data class AuthorHit(
    override val id: Int,
    override val name: String,
    val workCount: Int,
    val born: Int? = null,
    override val photo: Boolean = false,
) : AuthorEntry

/** Everything known about an author. [translated] is true for a machine translation. */
@Serializable
data class Author(
    override val id: Int,
    override val name: String,
    val workCount: Int,
    val names: List<String> = emptyList(),
    val legalName: String? = null,
    val born: Int? = null,
    val died: Int? = null,
    val birthDate: String? = null,
    val deathDate: String? = null,
    val birthplace: String? = null,
    val deathplace: String? = null,
    val bio: String? = null,
    val translated: Boolean = false,
    val bios: List<Text> = emptyList(),
    override val photo: Boolean = false,
    val records: List<LibraryRecord> = emptyList(),
    val nationality: List<String> = emptyList(),
    val occupations: List<String> = emptyList(),
    val education: List<String> = emptyList(),
    val writingLanguages: List<String> = emptyList(),
    val influences: List<String> = emptyList(),
    val movements: List<String> = emptyList(),
    val awards: List<Award> = emptyList(),
    val links: List<Link> = emptyList(),
) : AuthorEntry

@Serializable
data class Language(val language: String, val name: String, val workCount: Int)

/** An entry that readers corrected, [changed] in Unix seconds. */
@Serializable
data class Change(val kind: Kind, val id: Int, val changed: Long)

/**
 * Changes from the oldest on. A new release of the [catalogue] can change every entry.
 * [next] is the cursor of the next page.
 */
@Serializable
data class Changes(
    val catalogue: String,
    val total: Int,
    val results: List<Change>,
    val next: String? = null,
)

/** [sites] is how many independent sites state it, 0 for derived facts. */
@Serializable
data class Fact(
    val field: String,
    val value: String,
    val detail: String? = null,
    val sites: Int,
)

/**
 * One page of a site about a [kind], which can also be the author or series of a work.
 * [id] is the site's own id, [fetched] the time of the last fetch in Unix seconds.
 */
@Serializable
data class SiteRecord(
    val kind: Kind,
    val site: String,
    val id: String,
    val url: String,
    val fetched: Long,
    val facts: List<Fact>,
)

@Serializable
data class Facts(val kind: Kind, val id: Int, val records: List<SiteRecord>)

@Serializable
data class Suspect(val kind: Kind, val id: Int, val check: String, val detail: String)

/** [checks] counts the entries per check, [next] is the cursor of the next page. */
@Serializable
data class Suspects(
    val checks: Map<String, Int>,
    val total: Int,
    val results: List<Suspect>,
    val next: String? = null,
)

@Serializable
internal data class Results<Result>(val results: List<Result>)

@Serializable
internal data class IsbnMatch(val isbn: String, val book: Book)

@Serializable
internal data class Isbn(val isbn: String, val isbn10: String? = null)

@Serializable
internal data class Isbns(val results: List<Isbn>, val missing: List<Isbn>)

@Serializable
internal data class Failure(val code: String? = null, val message: String? = null)

@Serializable
internal data class FailedAnswer(val error: Failure)
