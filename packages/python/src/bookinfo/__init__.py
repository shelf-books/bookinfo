from __future__ import annotations

import gzip
import json
from collections.abc import Iterable
from http.client import HTTPException
from time import sleep
from typing import TYPE_CHECKING, Any, Literal, TypeAlias, TypedDict, TypeVar
from urllib.error import HTTPError
from urllib.parse import quote, urlencode
from urllib.request import Request, urlopen

from bookinfo.models import (
    Author,
    AuthorHit,
    AuthorRef,
    Book,
    CatalogueTag,
    Facts,
    IsbnCheck,
    IsbnMatch,
    Language,
    Series,
    SeriesHit,
    Suggestion,
    Suspects,
    TagDetails,
    Work,
    converter,
)

if TYPE_CHECKING:
    from typing_extensions import Unpack

__version__ = "3.3.0"
__all__ = [
    "BookInfo",
    "BookInfoError",
    "InvalidParameterError",
    "NetworkError",
    "NotFoundError",
    "RateLimitError",
    "UnavailableError",
    "author",
    "author_url",
    "author_works",
    "book_url",
    "catalogue",
    "check_isbn",
    "cover_url",
    "facts",
    "find_facts",
    "isbn",
    "isbns",
    "languages",
    "photo_url",
    "random",
    "recommend",
    "search",
    "search_authors",
    "search_series",
    "series",
    "series_url",
    "similar",
    "suggest",
    "suspects",
    "tag",
    "tags",
    "work",
    "works",
]

BASE_URL = "https://shlf.bid"
HEADERS = {
    "User-Agent": f"bookinfo-python/{__version__}",
    "Accept": "application/json",
    "Accept-Encoding": "gzip",
}
MAX_RETRY_DELAY = 30

T = TypeVar("T")
Sort: TypeAlias = Literal["popular", "year", "newest", "title", "rating"]
Kind: TypeAlias = Literal["work", "author", "series"]


class InLanguage(TypedDict, total=False):
    language: str | None


class Limit(TypedDict, total=False):
    limit: int | None


class Paging(Limit, total=False):
    page: int | None
    cursor: int | None


class Filters(TypedDict, total=False):
    author: int | None
    tag: str | None
    year_from: int | None
    year_to: int | None
    cover: bool | None


class SearchOptions(InLanguage, Filters, Paging):
    pass


class RandomOptions(InLanguage, Filters):
    pass


class CatalogueOptions(Filters, Paging, total=False):
    sort: Sort | None


class LimitOptions(InLanguage, Limit):
    pass


class AuthorWorksOptions(InLanguage, Filters, Paging, total=False):
    sort: Sort | None


class SuspectOptions(Limit, total=False):
    check: str | None
    kind: Literal["work", "author"] | None
    cursor: str | None


class BookInfoError(Exception):
    def __init__(
        self, status: int, code: str, message: str, retry_after: float | None = None
    ):
        super().__init__(status, code, message, retry_after)
        self.status = status
        self.code = code
        self.message = message
        self.retry_after = retry_after

    def __str__(self) -> str:
        return f"{self.code}: {self.message}"


class NotFoundError(BookInfoError):
    pass


class InvalidParameterError(BookInfoError):
    pass


class RateLimitError(BookInfoError):
    pass


class UnavailableError(BookInfoError):
    pass


class NetworkError(BookInfoError):
    pass


ERRORS = {
    400: InvalidParameterError,
    404: NotFoundError,
    429: RateLimitError,
    502: UnavailableError,
    503: UnavailableError,
    504: UnavailableError,
}
TEMPORARY_ERRORS = (RateLimitError, UnavailableError, NetworkError)


def _encode(value: Any) -> str:
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, Iterable) and not isinstance(value, str):
        return ",".join(map(str, value))
    return str(value)


def _seconds(value: str) -> float | None:
    try:
        return max(0, float(value))
    except ValueError:
        return None


def _body(response: Any) -> bytes:
    body = response.read()
    zipped = response.headers.get("Content-Encoding") == "gzip"
    return gzip.decompress(body) if zipped else body


def _http_error(error: HTTPError) -> BookInfoError:
    retry_after = _seconds(error.headers.get("Retry-After", ""))
    kind = ERRORS.get(error.code, BookInfoError)
    try:
        details = json.loads(_body(error))["error"]
        return kind(error.code, details["code"], details["message"], retry_after)
    except (OSError, EOFError, ValueError, LookupError, TypeError):
        return kind(error.code, "http_error", error.reason, retry_after)


def _download(url: str, timeout: float) -> bytes:
    try:
        with urlopen(Request(url, headers=HEADERS), timeout=timeout) as response:
            return _body(response)
    except HTTPError as error:
        raise _http_error(error) from error
    except (OSError, EOFError, HTTPException) as error:
        raise NetworkError(0, "network_error", str(error) or repr(error)) from error


class BookInfo:
    def __init__(
        self, base_url: str = BASE_URL, *, timeout: float = 10, retries: int = 2
    ):
        self.base_url = base_url.rstrip("/")
        self.timeout = timeout
        self.retries = retries

    def _fetch(self, path: str, params: dict[str, Any]) -> bytes:
        query = {
            key: _encode(value) for key, value in params.items() if value is not None
        }
        url = f"{self.base_url}/api/v1{path}"
        if query:
            url += f"?{urlencode(query, safe=',')}"

        for attempt in range(self.retries):
            try:
                return _download(url, self.timeout)
            except TEMPORARY_ERRORS as error:
                delay = 2**attempt if error.retry_after is None else error.retry_after
                sleep(min(delay, MAX_RETRY_DELAY))

        return _download(url, self.timeout)

    def _get(self, hint: type[T], path: str, key: str = "", **params: Any) -> T:
        body = self._fetch(path, params)
        try:
            answer = json.loads(body)
            return converter(hint)(answer[key] if key else answer)
        except (ValueError, TypeError, AttributeError, LookupError) as error:
            raise BookInfoError(200, "invalid_response", str(error)) from error

    def search(self, q: str = "", **options: Unpack[SearchOptions]) -> list[Book]:
        return self._get(list[Book], "/search", "results", q=q, **options)

    def suggest(self, q: str, **options: Unpack[InLanguage]) -> list[Suggestion]:
        return self._get(list[Suggestion], "/suggest", "suggestions", q=q, **options)

    def work(self, work_id: int, **options: Unpack[InLanguage]) -> Work:
        return self._get(Work, f"/works/{work_id}", **options)

    def works(self, work_ids: Iterable[int], **options: Unpack[InLanguage]) -> list[Book]:
        return self._get(list[Book], "/works", "results", ids=work_ids, **options)

    def similar(self, work_id: int, **options: Unpack[LimitOptions]) -> list[Book]:
        return self._get(list[Book], f"/similar/{work_id}", "results", **options)

    def recommend(
        self, work_ids: Iterable[int], **options: Unpack[LimitOptions]
    ) -> list[Book]:
        return self._get(list[Book], "/recommend", "results", ids=work_ids, **options)

    def random(self, **options: Unpack[RandomOptions]) -> Book:
        return self._get(Book, "/random", **options)

    def isbn(self, isbn: str) -> Book:
        return self._get(Book, f"/isbn/{quote(isbn, safe='')}", "book")

    def isbns(self, isbns: Iterable[str]) -> dict[str, Book]:
        matches = self._get(list[IsbnMatch], "/isbn", "results", isbns=isbns)
        return {match.isbn: match.book for match in matches}

    def check_isbn(self, isbn: str) -> IsbnCheck:
        return self._get(IsbnCheck, f"/isbn/{quote(isbn, safe='')}/check")

    def search_authors(self, q: str, **options: Unpack[Limit]) -> list[AuthorHit]:
        return self._get(list[AuthorHit], "/authors", "results", q=q, **options)

    def author(self, author_id: int, **options: Unpack[InLanguage]) -> Author:
        return self._get(Author, f"/authors/{author_id}", **options)

    def author_works(
        self, author_id: int, **options: Unpack[AuthorWorksOptions]
    ) -> list[Book]:
        return self._get(list[Book], f"/authors/{author_id}/works", "results", **options)

    def search_series(self, q: str, **options: Unpack[LimitOptions]) -> list[SeriesHit]:
        return self._get(list[SeriesHit], "/series", "results", q=q, **options)

    def series(self, series_id: int, **options: Unpack[InLanguage]) -> Series:
        return self._get(Series, f"/series/{series_id}", **options)

    def catalogue(self, language: str, **options: Unpack[CatalogueOptions]) -> list[Book]:
        path = f"/catalogue/{quote(language, safe='')}"
        return self._get(list[Book], path, "results", **options)

    def tags(self, **options: Unpack[InLanguage]) -> list[CatalogueTag]:
        return self._get(list[CatalogueTag], "/tags", "tags", **options)

    def tag(self, slug: str) -> TagDetails:
        return self._get(TagDetails, f"/tags/{quote(slug, safe='')}")

    def languages(self) -> list[Language]:
        return self._get(list[Language], "/languages", "languages")

    def facts(self, kind: Kind, entry_id: int, *, site: str | None = None) -> Facts:
        kinds = kind if kind == "series" else f"{kind}s"
        return self._get(Facts, f"/facts/{kinds}/{entry_id}", site=site)

    def find_facts(self, site: str, kind: Kind, site_id: str) -> list[Facts]:
        params = {"site": site, "kind": kind, "id": site_id}
        return self._get(list[Facts], "/facts/find", "results", **params)

    def suspects(self, **options: Unpack[SuspectOptions]) -> Suspects:
        return self._get(Suspects, "/facts/suspects", **options)

    def book_url(self, book: Book) -> str:
        return f"{self.base_url}/book/{book.id}/{book.language}"

    def author_url(self, author: AuthorRef, language: str = "en") -> str:
        return f"{self.base_url}/author/{author.id}/{language}"

    def series_url(self, series: Series | SeriesHit) -> str:
        return f"{self.base_url}/series/{series.id}/{series.language}"

    def cover_url(self, book: Book, width: Literal[160, 320, 640] = 320) -> str | None:
        if not book.cover:
            return None
        return f"{self.base_url}/book/{book.id}/{book.language}/{width}.avif"

    def photo_url(
        self, author: Author | AuthorHit, width: Literal[96, 192] = 192
    ) -> str | None:
        if not author.photo:
            return None
        return f"{self.base_url}/author/{author.id}/{width}.avif"


default_client = BookInfo()
search = default_client.search
suggest = default_client.suggest
work = default_client.work
works = default_client.works
isbn = default_client.isbn
isbns = default_client.isbns
check_isbn = default_client.check_isbn
search_series = default_client.search_series
series = default_client.series
search_authors = default_client.search_authors
author = default_client.author
author_works = default_client.author_works
similar = default_client.similar
recommend = default_client.recommend
random = default_client.random
catalogue = default_client.catalogue
tags = default_client.tags
tag = default_client.tag
languages = default_client.languages
facts = default_client.facts
find_facts = default_client.find_facts
suspects = default_client.suspects
book_url = default_client.book_url
author_url = default_client.author_url
series_url = default_client.series_url
cover_url = default_client.cover_url
photo_url = default_client.photo_url
