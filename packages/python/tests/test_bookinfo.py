# Copyright the bookinfo contributors
# SPDX-License-Identifier: MIT

import gzip
import io
import json
import os
import pickle
from urllib.error import HTTPError, URLError

import pytest

import bookinfo
from bookinfo import BookInfo, BookInfoError
from bookinfo.models import AuthorHit, Book, SeriesHit, converter


class Reply(io.BytesIO):
    def __init__(self, body, headers=None):
        super().__init__(body)
        self.headers = headers or {}


class FakeServer:
    def __init__(self):
        self.requests = []
        self.replies = [{}]

    def __call__(self, request, timeout):
        self.requests.append(request)
        reply = self.replies.pop(0) if len(self.replies) > 1 else self.replies[0]
        if callable(reply):
            reply = reply(request)
        if isinstance(reply, Exception):
            raise reply
        if isinstance(reply, Reply):
            return reply
        return Reply(reply if isinstance(reply, bytes) else json.dumps(reply).encode())

    @property
    def urls(self):
        return [request.full_url for request in self.requests]


@pytest.fixture(autouse=True)
def server(monkeypatch):
    fake = FakeServer()
    monkeypatch.setattr(bookinfo, "urlopen", fake)
    return fake


@pytest.fixture(autouse=True)
def delays(monkeypatch):
    recorded = []
    monkeypatch.setattr(bookinfo, "sleep", recorded.append)
    return recorded


def http_error(status, body=b"", headers=None):
    return HTTPError("url", status, "Bad Gateway", headers or {}, io.BytesIO(body))


def api_error(status, code, retry_after=None):
    body = json.dumps({"error": {"code": code, "message": "nope"}}).encode()
    return http_error(status, body, {"Retry-After": retry_after} if retry_after else None)


def work_json(work_id):
    return {"id": work_id, "language": "en", "title": "Dune", "authors": []}


API = "https://shlf.bid/api/v1"


@pytest.mark.parametrize(
    ("call", "url"),
    [
        (
            lambda: bookinfo.search("dune", tag="sci fi", cover=True, language=None),
            f"{API}/search?q=dune&tag=sci+fi&cover=true",
        ),
        (lambda: bookinfo.works([1, 2, 3]), f"{API}/works?ids=1,2,3"),
        (lambda: bookinfo.recommend((4,), limit=3), f"{API}/recommend?ids=4&limit=3"),
        (lambda: bookinfo.isbns("0747532699"), f"{API}/isbn?isbns=0747532699"),
        (lambda: bookinfo.isbn("0-306/40615 2"), f"{API}/isbn/0-306%2F40615%202"),
        (
            lambda: bookinfo.catalogue("de", page=2, sort="rating"),
            f"{API}/search?q=&language=de&page=2&sort=rating",
        ),
        (
            lambda: bookinfo.search("dune", limit=250, cursor=2500),
            f"{API}/search?q=dune&limit=250&cursor=2500",
        ),
        (
            lambda: bookinfo.facts("work", 5, site="goodreads"),
            f"{API}/facts/work/5?site=goodreads",
        ),
        (lambda: bookinfo.facts("series", 5), f"{API}/facts/series/5"),
        (lambda: bookinfo.tag("sci fi"), f"{API}/tags?slug=sci+fi"),
        (
            lambda: bookinfo.find_facts("wikidata", "author", "Q1"),
            f"{API}/facts?site=wikidata&kind=author&id=Q1",
        ),
        (
            lambda: bookinfo.suspects(check="birth_dates", cursor="20"),
            f"{API}/facts/suspects?check=birth_dates&cursor=20",
        ),
        (
            lambda: bookinfo.suggest("tolk", language="de", limit=5),
            f"{API}/suggest?q=tolk&language=de&limit=5",
        ),
        (lambda: bookinfo.similar(4, limit=3), f"{API}/recommend?ids=4&limit=3"),
        (lambda: bookinfo.check_isbn("0-306"), f"{API}/isbn?isbns=0-306"),
        (lambda: bookinfo.find_works("ol:OL1W"), f"{API}/works?record=ol%3AOL1W"),
        (lambda: bookinfo.find_authors("ol:OL1A"), f"{API}/authors?record=ol%3AOL1A"),
        (lambda: bookinfo.authors([1, 2]), f"{API}/authors?ids=1,2"),
        (
            lambda: bookinfo.editions(5, language="de", cursor=20),
            f"{API}/works/5/editions?language=de&cursor=20",
        ),
        (
            lambda: bookinfo.changes(1766500000, limit=250),
            f"{API}/changes?since=1766500000&limit=250",
        ),
    ],
)
def test_calls_build_the_documented_url(server, call, url):
    server.replies = [{"results": [], "book": work_json(1)}]

    call()

    assert server.urls == [url]
    assert (
        server.requests[0].get_header("User-agent")
        == f"bookinfo-python/{bookinfo.__version__}"
    )


@pytest.mark.parametrize(
    ("reply", "status", "code"),
    [
        (api_error(404, "not_found"), 404, "not_found"),
        (http_error(400, b"<html>bad request</html>"), 400, "http_error"),
        (http_error(400, b'{"error": "boom"}'), 400, "http_error"),
        (b"<html>captcha", 200, "invalid_response"),
        ([], 200, "invalid_response"),
        ({"results": 5}, 200, "invalid_response"),
        ({"results": ["en"]}, 200, "invalid_response"),
    ],
)
def test_failures_raise_book_info_error(server, reply, status, code):
    server.replies = [reply]

    with pytest.raises(BookInfoError) as raised:
        bookinfo.languages()

    assert (raised.value.status, raised.value.code) == (status, code)


@pytest.mark.parametrize(
    ("reply", "error"),
    [
        (api_error(404, "not_found"), bookinfo.NotFoundError),
        (api_error(400, "invalid_parameter"), bookinfo.InvalidParameterError),
        (http_error(429, b"<html>slow down</html>"), bookinfo.RateLimitError),
        (api_error(503, "unavailable"), bookinfo.UnavailableError),
        (URLError("refused"), bookinfo.NetworkError),
        (http_error(500), BookInfoError),
    ],
)
def test_each_failure_has_its_own_error(server, reply, error):
    server.replies = [reply]

    with pytest.raises(BookInfoError) as raised:
        BookInfo(retries=0).languages()

    assert type(raised.value) is error


@pytest.mark.parametrize(
    ("reply", "code"),
    [
        (lambda request: api_error(503, "unavailable"), "unavailable"),
        (URLError("refused"), "network_error"),
    ],
)
def test_temporary_failures_back_off_then_give_up(server, delays, reply, code):
    server.replies = [reply]

    with pytest.raises(BookInfoError, match=code):
        bookinfo.languages()

    assert len(server.requests) == 3
    assert delays == [1, 2]


@pytest.mark.parametrize(("retry_after", "waited"), [("3", 3), ("9999", 30), ("-5", 0)])
def test_retry_after_is_honoured_within_limits(server, delays, retry_after, waited):
    server.replies = [api_error(429, "rate_limited", retry_after), {"results": []}]

    assert bookinfo.languages() == []
    assert delays == [waited]


def test_client_errors_are_not_retried(server, delays):
    server.replies = [api_error(400, "invalid_parameter")]

    with pytest.raises(BookInfoError):
        bookinfo.search("x", limit=99)

    assert len(server.requests) == 1
    assert delays == []


def test_retries_can_be_disabled(server):
    server.replies = [ConnectionResetError("dropped")]

    with pytest.raises(BookInfoError, match="dropped"):
        BookInfo(retries=0).languages()

    assert len(server.requests) == 1


def test_errors_carry_their_details_and_survive_pickling():
    error = pickle.loads(pickle.dumps(BookInfoError(429, "rate_limited", "slow", 5)))

    assert (error.status, error.retry_after, str(error)) == (429, 5, "rate_limited: slow")


def test_omitted_fields_are_none_or_empty_at_every_level(server):
    server.replies = [
        {
            **work_json(5),
            "languages": [],
            "series": {"id": 5, "name": "Dune", "position": 1, "next": 6, "new": True},
            "editions": [{"isbn": "9780441172719"}],
        }
    ]

    work = bookinfo.work(5)

    assert work.year is None and work.description is None and work.stats is None
    assert work.awards == [] and work.tags == []
    assert work.series.previous is None and work.series.next == 6
    assert work.editions[0].isbn == "9780441172719" and work.editions[0].formats == []


def test_lists_and_lookups_return_their_books(server):
    match = {"isbn": "9780441172719", "book": work_json(5)}
    server.replies = [{"results": [match]}, {"book": work_json(5)}]

    assert bookinfo.isbns(["0441172717"])["9780441172719"].id == 5
    assert bookinfo.isbn("0441172717").title == "Dune"


def test_a_random_book_is_one_or_not_found(server):
    server.replies = [{"results": [work_json(5)]}, {"results": []}]

    assert bookinfo.random(cover=False).id == 5
    assert server.urls == [f"{API}/search?q=&cover=false&sort=random&limit=1"]
    with pytest.raises(bookinfo.NotFoundError):
        bookinfo.random()


def test_isbns_are_checked_and_converted(server):
    isbn = {"isbn": "9780306406157", "isbn10": "0306406152"}
    server.replies = [
        {"results": [], "missing": [isbn]},
        {"results": [{**isbn, "book": work_json(5)}], "missing": []},
        {"results": [], "missing": [], "invalid": ["123"]},
    ]

    checks = [bookinfo.check_isbn("0-306-40615-2") for _ in range(3)]

    assert [check.valid for check in checks] == [True, True, False]
    assert checks[0] == checks[1]
    assert (checks[0].isbn13, checks[0].isbn10) == ("9780306406157", "0306406152")


def test_image_links_follow_the_base_url():
    client = BookInfo("http://localhost:8080/")
    book = converter(Book)({**work_json(5), "cover": True})
    author = converter(AuthorHit)({"id": 7, "name": "Frank Herbert", "photo": True})

    assert client.cover_url(book, 640) == "http://localhost:8080/book/5/en/640.avif"
    assert client.photo_url(author) == "http://localhost:8080/author/7/192.avif"
    by_isbn = "http://localhost:8080/api/v1/isbn/0-441%2F1/cover?width=640"
    assert client.isbn_cover_url("0-441/1", 640) == by_isbn
    assert bookinfo.cover_url(converter(Book)(work_json(5))) is None


def test_page_links_name_their_language():
    client = BookInfo("http://localhost:8080/")
    book = converter(Book)(work_json(5))
    author = converter(AuthorHit)({"id": 7, "name": "Frank Herbert"})
    series = converter(SeriesHit)({"id": 5, "name": "Dune", "language": "de"})

    assert client.book_url(book) == "http://localhost:8080/book/5/en"
    assert client.author_url(author) == "http://localhost:8080/author/7/en"
    assert client.author_url(author, "de") == "http://localhost:8080/author/7/de"
    assert client.series_url(series) == "http://localhost:8080/series/5/de"


def test_compressed_answers_are_unpacked(server):
    body = gzip.compress(json.dumps({"results": []}).encode())
    server.replies = [Reply(body, {"Content-Encoding": "gzip"})]

    assert bookinfo.languages() == []
    assert server.requests[0].get_header("Accept-encoding") == "gzip"


def test_every_method_has_a_module_level_function():
    methods = [name for name in vars(BookInfo) if not name.startswith("_")]

    assert all(
        getattr(bookinfo, name).__func__ is vars(BookInfo)[name] for name in methods
    )


@pytest.mark.skipif("BOOKINFO_LIVE" not in os.environ, reason="calls the real API")
def test_live_api_matches_the_models(monkeypatch):
    monkeypatch.undo()
    client = BookInfo(os.environ["BOOKINFO_LIVE"])

    book = client.isbn("978-0-7475-3269-9")
    work = client.work(book.id)
    series = client.series(work.series.id)
    author = client.author(work.authors[0].id)

    assert len(client.catalogue("en", limit=1)) == 1 and client.languages()
    assert client.suggest("harry") and book.cover is True
    assert author.name == "J. K. Rowling" and client.tags()[0].work_count > 0
    assert client.tag("fantasy")[0].work_count > 0
    assert client.find_works("ol:OL82563W")[0].id == 82563
    assert client.editions(work.id, limit=2)[1].formats
    assert client.random(tag="fantasy").id and client.changes(0).catalogue
    assert client.check_isbn("0-306-40615-2").isbn13 == "9780306406157"
    assert client.similar(work.id, limit=1) and client.authors([author.id])[0].work_count

    assert work.title == book.title
    assert work.authors[0].name == "J. K. Rowling"
    assert [volume.position for volume in series.works][:2] == [1, 2]
    assert work.records[0].url and author.records[0].source

    record = client.facts("author", author.id).records[0]
    assert record.facts[0].sites >= 0
    assert client.find_facts(record.site, "author", record.id)
    assert client.suspects(limit=1).results[0].check
