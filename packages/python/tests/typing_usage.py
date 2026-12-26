# Copyright the bookinfo contributors
# SPDX-License-Identifier: MIT

import bookinfo
from bookinfo import BookInfo, BookInfoError


def browse() -> list[str]:
    books = bookinfo.search("dune", tag="fantasy", page=2)
    books += bookinfo.catalogue("en", tag=None, sort="rating", limit=100)
    return [book.title for book in books if bookinfo.cover_url(book, width=640)]


def details() -> int:
    client = BookInfo(timeout=5, retries=0)
    work = client.work(82563, language="en")
    client.similar(work.id, limit=3)
    client.recommend([work.id], language="de")
    client.search(language="de", sort="random")
    client.editions(work.id, language="de", page=2)
    client.changes(0, limit=5)
    client.random(tag="fantasy", cover=True)
    client.author_works(1, sort="year", tag="fantasy", year_from=1990, limit=5)
    client.facts("work", work.id, site="goodreads")
    client.suspects(kind="author", limit=5)
    client.author_url(work.authors[0], "de")
    titles = [book.title for book in client.isbns(["9780747532699"]).values()]
    if work.series is not None and work.series.next is not None:
        return work.series.next
    return work.year or len(titles)


def failures() -> float:
    try:
        bookinfo.isbn("0747532699")
    except BookInfoError as error:
        return error.retry_after or error.status
    return 0
