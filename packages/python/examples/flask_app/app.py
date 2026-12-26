# Copyright the bookinfo contributors
# SPDX-License-Identifier: MIT

import re
from functools import cache
from urllib.parse import urlencode

from flask import Flask, redirect, render_template, request, url_for

import bookinfo
from bookinfo import BookInfoError

PAGE_SIZE = 24
ISBN_PATTERN = re.compile(r"[\d -]{9,16}[\dXx]")
FILTER_KEYS = ("language", "tag", "year_from", "year_to", "sort", "page")

app = Flask(__name__)
app.jinja_env.globals.update(cover_url=bookinfo.cover_url, photo_url=bookinfo.photo_url)


@cache
def popular_tags():
    return bookinfo.tags()[:40]


@cache
def catalogue_languages():
    return bookinfo.languages()


def filters():
    return {key: request.args[key] for key in FILTER_KEYS if request.args.get(key)}


@app.template_global()
def page_url(number):
    return f"{request.path}?{urlencode({**request.args.to_dict(), 'page': number})}"


@app.context_processor
def shared():
    return {
        "page_size": PAGE_SIZE,
        "popular_tags": popular_tags,
        "catalogue_languages": catalogue_languages,
    }


@app.errorhandler(BookInfoError)
def show_error(error):
    status = error.status if error.status >= 400 else 502
    return render_template("error.html", error=error), status


@app.get("/")
def home():
    options = {"limit": PAGE_SIZE, **filters()}
    language = options.pop("language", "en")
    books = bookinfo.catalogue(language, **options)
    return render_template("home.html", books=books, title="Most read books")


@app.get("/search")
def search():
    query = request.args.get("q", "").strip()
    if ISBN_PATTERN.fullmatch(query):
        return redirect(url_for("isbn", isbn=query))
    books = bookinfo.search(query, limit=PAGE_SIZE, **filters())
    title = f"Results for “{query}”" if query else "All books"
    return render_template("home.html", books=books, title=title)


@app.get("/book/<int:work_id>")
def book(work_id):
    work = bookinfo.work(work_id, **filters())
    similar = bookinfo.similar(work.id, language=work.language, limit=6)
    return render_template("book.html", book=work, similar=similar)


@app.get("/isbn/<isbn>")
def isbn(isbn):
    work = bookinfo.isbn(isbn)
    return redirect(url_for("book", work_id=work.id, language=work.language))


@app.get("/random")
def random():
    work = bookinfo.random(**filters())
    return redirect(url_for("book", work_id=work.id, language=work.language))


@app.get("/author/<int:author_id>")
def author(author_id):
    books = bookinfo.author_works(author_id, limit=PAGE_SIZE, **filters())
    return render_template("author.html", author=bookinfo.author(author_id), books=books)


@app.get("/series/<int:series_id>")
def series(series_id):
    return render_template("series.html", series=bookinfo.series(series_id, **filters()))


if __name__ == "__main__":
    app.run()
