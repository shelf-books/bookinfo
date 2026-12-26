# Copyright the bookinfo contributors
# SPDX-License-Identifier: MIT

from collections.abc import Callable
from dataclasses import dataclass, fields, is_dataclass
from functools import cache
from types import NoneType
from typing import Any, Literal, get_args, get_origin

model = dataclass(frozen=True)


@model
class AuthorRef:
    id: int
    name: str


@model
class Stats:
    readers: int
    ratings: int
    rating: float | None
    editions: int


@model
class Book:
    id: int
    language: str
    title: str
    subtitle: str | None
    authors: list[AuthorRef]
    year: int | None
    cover: bool
    stats: Stats | None


@model
class Text:
    language: str
    text: str


@model
class Tag:
    slug: str
    label: str


@model
class CatalogueTag(Tag):
    category: str
    language: str
    work_count: int


@model
class Contributor:
    role: str
    name: str


@model
class Link:
    label: str
    url: str


@model
class Award:
    name: str
    result: str | None
    year: int | None


@model
class Adaptation:
    title: str
    medium: str | None
    year: int | None


@model
class RelatedWork:
    title: str
    relation: str | None


@model
class SeriesPlace:
    id: int
    name: str
    position: int
    previous: int | None
    next: int | None


@model
class Record:
    source: str
    id: str
    url: str | None


@model
class Amount:
    amount: str
    currency: str


@model
class Edition:
    isbn: str | None
    year: int | None
    publisher: str | None
    formats: list[str]
    pages: int | None
    language: str | None
    translator: str | None
    narrator: str | None
    list_price: Amount | None
    cover: int | None
    identifier: str | None


@model
class Price:
    amount: str
    currency: str
    date: str


@model
class Offer:
    store: str
    country: str | None
    url: str
    price: Price | None


@model
class LanguageTitle:
    language: str
    title: str


@model
class Work(Book):
    languages: list[LanguageTitle]
    description: Text | None
    translated: bool
    descriptions: list[Text]
    titles: list[Text]
    original_title: str | None
    original_language: str | None
    first_published: int | None
    tags: list[Tag]
    series: SeriesPlace | None
    translators: list[str]
    contributors: list[Contributor]
    records: list[Record]
    isbns: list[str]
    editions: list[Edition]
    form: str | None
    audience: str | None
    pages: int | None
    words: int | None
    narration: str | None
    pace: str | None
    settings: list[str]
    periods: list[str]
    characters: list[str]
    content_notes: list[str]
    adaptations: list[Adaptation]
    related: list[RelatedWork]
    awards: list[Award]
    links: list[Link]
    buy: list[Offer]


@model
class Suggestion:
    kind: Literal["author", "work"]
    id: int
    label: str
    language: str | None
    author: str | None
    year: int | None


@model
class Isbn:
    isbn: str
    isbn10: str | None


@model
class IsbnMatch(Isbn):
    book: Book


@model
class IsbnAnswer:
    results: list[IsbnMatch]
    missing: list[Isbn]


@model
class IsbnCheck:
    valid: bool
    isbn13: str | None
    isbn10: str | None


@model
class SeriesHit:
    id: int
    name: str
    language: str
    volumes: int


@model
class Volume(Book):
    position: int


@model
class Series:
    id: int
    name: str
    language: str
    works: list[Volume]


@model
class AuthorHit(AuthorRef):
    work_count: int
    born: int | None
    photo: bool


@model
class Author(AuthorRef):
    work_count: int | None
    names: list[str]
    legal_name: str | None
    born: int | None
    died: int | None
    birth_date: str | None
    death_date: str | None
    birthplace: str | None
    deathplace: str | None
    bio: str | None
    translated: bool
    bios: list[Text]
    photo: bool
    records: list[Record]
    nationality: list[str]
    occupations: list[str]
    education: list[str]
    writing_languages: list[str]
    influences: list[str]
    movements: list[str]
    awards: list[Award]
    links: list[Link]


@model
class Language:
    language: str
    name: str
    work_count: int


@model
class Change:
    kind: Literal["work", "author", "series"]
    id: int
    changed: int


@model
class Changes:
    catalogue: str
    total: int
    results: list[Change]
    next: str | None


@model
class Fact:
    field: str
    value: str
    detail: str | None
    sites: int


@model
class SiteRecord:
    site: str
    id: str
    url: str
    fetched: int
    facts: list[Fact]


@model
class Facts:
    kind: Literal["work", "author", "series"]
    id: int
    records: list[SiteRecord]


@model
class Suspect:
    kind: Literal["work", "author", "series"]
    id: int
    check: str
    detail: str


@model
class Suspects:
    checks: dict[str, int]
    total: int
    results: list[Suspect]
    next: str | None


@cache
def converter(hint: Any) -> Callable[[Any], Any]:
    if isinstance(hint, type) and is_dataclass(hint):
        steps = [(field.name, converter(field.type)) for field in fields(hint)]
        return lambda value: hint(*[step(value.get(name)) for name, step in steps])

    if hint is bool:
        return bool

    arguments = get_args(hint)

    if get_origin(hint) is list:
        convert = converter(arguments[0])
        return lambda value: [convert(entry) for entry in value or []]

    if NoneType in arguments:
        convert = converter(arguments[0])
        return lambda value: None if value is None else convert(value)

    return lambda value: value
