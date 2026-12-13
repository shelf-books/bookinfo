use super::{
    books::{Details, Edition, Printing},
    facts::{About, TAG_FIELDS, humanized, slug},
    filter::{Filter, wanted_language},
    isbn::{check_isbn, isbn_key, isbn13},
    languages::english_name,
    library::{Library, is_open_library},
    names::{aliases, formats, record_page},
    search::Query,
    stores::offers,
    words::words,
};
use crate::{
    Adaptation, Author, AuthorHit, AuthorRef, Award, Book, CatalogueTag, Contributor,
    Error, IsbnCheck, Language, LanguageTitle, Link, ListPrice, Offer, Options, Price,
    Record, RelatedWork, Result, Series, SeriesHit, SeriesPlace, Sort, Stats, Suggestion,
    Tag, Text, Volume, Work,
};
use serde::{Serialize, Serializer};
use std::{
    cmp::Reverse,
    collections::HashSet,
    hash::{BuildHasher, RandomState},
    time::{SystemTime, UNIX_EPOCH},
};

const DEFAULT_LIMIT: usize = 20;
const DEFAULT_SIMILAR: usize = 12;
const DEFAULT_NAMES: usize = 5;
/// How many books a search finds at most, and how many of the most read are sorted.
const MAX_BOOKS: usize = 2500;
const SEARCHED: usize = 50;
const SUGGESTED_BOOKS: usize = 6;
const SUGGESTED_AUTHORS: usize = 2;
const RANDOM_DEPTH: usize = 1000;
const WELL_RATED: u32 = 50;

/// Some books of a longer list.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[non_exhaustive]
pub struct Page {
    pub results: Vec<Book>,
    /// Whether there are books after these.
    pub more: bool,
    /// The [`cursor`](Options::cursor) of the books after these.
    #[serde(serialize_with = "as_text", skip_serializing_if = "Option::is_none")]
    pub next: Option<u32>,
    /// How many books the whole list has, if that is known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[non_exhaustive]
pub struct Works {
    pub results: Vec<Book>,
    pub missing: Vec<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[non_exhaustive]
pub struct IsbnMatch {
    /// The ISBN-13.
    pub isbn: String,
    pub book: Book,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[non_exhaustive]
pub struct Isbns {
    pub results: Vec<IsbnMatch>,
    pub missing: Vec<String>,
    pub invalid: Vec<String>,
}

fn as_text<S: Serializer>(
    next: &Option<u32>,
    serializer: S,
) -> std::result::Result<S::Ok, S::Error> {
    serializer.collect_str(&next.unwrap_or_default())
}

fn not_found(what: &str) -> Error {
    let (code, message) = ("not_found".to_string(), format!("{what} not found"));
    Error::Api {
        status: 404,
        code,
        message,
    }
}

pub fn invalid(message: &str) -> Error {
    let (code, message) = ("invalid_parameter".to_string(), message.to_string());
    Error::Api {
        status: 400,
        code,
        message,
    }
}

/// How many results are wanted.
fn limit(options: &Options<'_>, default: usize) -> Result<usize> {
    match options.limit {
        None => Ok(default),
        Some(0) => Err(invalid("limit must be at least 1")),
        Some(limit) => Ok(limit as usize),
    }
}

/// The books before the wanted ones, and how many are wanted.
fn paging(options: &Options<'_>) -> Result<(usize, usize)> {
    let limit = limit(options, DEFAULT_LIMIT)?;
    let skipped = match (options.cursor, options.page) {
        (Some(cursor), _) => cursor as usize,
        (None, Some(0)) => return Err(invalid("page must be at least 1")),
        (None, page) => (page.unwrap_or(1) as usize - 1).saturating_mul(limit),
    };
    Ok((skipped, limit))
}

/// The calls of [`Client`](crate::Client).
impl Library {
    /// Finds books by title, author or ISBN, at most 2,500 for one query. Uses every
    /// option but `sort`.
    pub fn search(&self, query: &str, options: Options<'_>) -> Result<Page> {
        let (skipped, limit) = paging(&options)?;
        let filter = Filter::new(&self.books, &options)?;
        let query = query.trim();
        if query.is_empty() {
            return Ok(self.page(filter.browse(self), (skipped, limit)));
        }
        let wanted = skipped
            .saturating_add(limit)
            .saturating_add(1)
            .min(MAX_BOOKS);
        let hits = Query::new(&self.books, query)
            .search(wanted, |_, edition| filter.accepts(self, edition));
        Ok(self.page(hits.iter().map(|hit| hit.edition), (skipped, limit)))
    }

    /// Completes the text of a search box. Uses `language`.
    pub fn suggest(&self, query: &str, options: Options<'_>) -> Result<Vec<Suggestion>> {
        let language = wanted_language(&self.books, &options)?;
        let query = query.trim_start();
        let hits = Query::new(&self.books, query)
            .search(SUGGESTED_BOOKS, |_, edition| {
                language.is_none_or(|wanted| edition.language == wanted)
            });
        let found: Vec<u32> = hits.iter().map(|hit| hit.edition).collect();
        let authors = self.named_authors(&found, query).into_iter();
        let authors = authors
            .take(SUGGESTED_AUTHORS)
            .map(|(author, name)| Suggestion {
                kind: "author".to_string(),
                id: self.author_number(author),
                label: name.to_string(),
                ..Default::default()
            });
        let books = found.iter().map(|&number| {
            let (edition, card) = self.card(number);
            Suggestion {
                kind: "work".to_string(),
                id: self.id(edition),
                label: card.title.to_string(),
                language: Some(self.books.code(edition.language).to_string()),
                author: filled(self.first_author(&card)),
                year: known_year(edition),
            }
        });
        Ok(authors.chain(books).collect())
    }

    /// Everything known about a book. Uses `language`.
    pub fn work(&self, id: u32, options: Options<'_>) -> Result<Work> {
        Ok(self.full_work(self.chosen(id, &options)?))
    }

    /// Several books at once. Uses `language`.
    pub fn works(&self, ids: &[u32], options: Options<'_>) -> Result<Works> {
        let language = wanted_language(&self.books, &options)?;
        let mut works = Works::default();
        for &id in ids {
            match self.books.group(id) {
                Some(group) => {
                    works
                        .results
                        .push(self.book(self.books.shown(group, language)));
                }
                None => works.missing.push(id),
            }
        }
        Ok(works)
    }

    /// Books like this one. Uses `language` and `limit`.
    pub fn similar(&self, id: u32, options: Options<'_>) -> Result<Vec<Book>> {
        let limit = limit(&options, DEFAULT_SIMILAR)?;
        let number = self.chosen(id, &options)?;
        let group = self.books.edition(number).group;
        Ok(self.list(&self.similar_editions(number, &[group], limit)))
    }

    /// Books like all of some books. Uses `language` and `limit`.
    pub fn recommend(&self, ids: &[u32], options: Options<'_>) -> Result<Vec<Book>> {
        let limit = limit(&options, DEFAULT_SIMILAR)?;
        let language = wanted_language(&self.books, &options)?;
        let groups = ids.iter().filter_map(|&id| self.books.group(id));
        let seeds: Vec<u32> = groups
            .map(|group| self.books.shown(group, language))
            .collect();
        Ok(self.list(&self.recommended_editions(&seeds, language, limit)))
    }

    /// A popular book. Uses `language` and the filters.
    pub fn random(&self, options: Options<'_>) -> Result<Book> {
        let filter = Filter::new(&self.books, &options)?;
        let languages = match filter.language {
            Some(language) => language..language + 1,
            None => 0..self.books.languages.len() as u8,
        };
        let popular = languages.flat_map(|language| {
            self.books
                .listed(language)
                .iter()
                .take(RANDOM_DEPTH)
                .copied()
        });
        let mut popular: Vec<u32> = popular.collect();
        while !popular.is_empty() {
            let chosen = RandomState::new().hash_one(0) % popular.len() as u64;
            let number = popular.swap_remove(chosen as usize);
            if filter.accepts(self, self.books.edition(number)) {
                return Ok(self.book(number));
            }
        }
        let first = filter.browse(self).next();
        first
            .map(|number| self.book(number))
            .ok_or_else(|| not_found("Matching work"))
    }

    /// The book behind an ISBN-10 or ISBN-13, dashes allowed.
    pub fn isbn(&self, isbn: &str) -> Result<Book> {
        let key = isbn_key(isbn).ok_or_else(|| invalid("not a valid ISBN"))?;
        let found = self.books.isbn(key).ok_or_else(|| not_found("ISBN"))?;
        Ok(self.book(found))
    }

    /// The books behind several ISBNs.
    pub fn isbns(&self, isbns: &[&str]) -> Isbns {
        let mut found = Isbns::default();
        for &isbn in isbns {
            let Some(key) = isbn_key(isbn) else {
                found.invalid.push(isbn.to_string());
                continue;
            };
            match self.books.isbn(key) {
                Some(number) => found.results.push(IsbnMatch {
                    isbn: isbn13(key),
                    book: self.book(number),
                }),
                None => found.missing.push(isbn.to_string()),
            }
        }
        found
    }

    /// Validates any ISBN and converts between ISBN-10 and ISBN-13.
    pub fn check_isbn(&self, isbn: &str) -> IsbnCheck {
        check_isbn(isbn)
    }

    /// Finds authors by name. Uses `limit`.
    pub fn search_authors(
        &self,
        query: &str,
        options: Options<'_>,
    ) -> Result<Vec<AuthorHit>> {
        let limit = limit(&options, DEFAULT_NAMES)?;
        let query = query.trim();
        let hits = Query::new(&self.books, query).search(SEARCHED, |_, _| true);
        let found: Vec<u32> = hits.iter().map(|hit| hit.edition).collect();
        let authors = self.named_authors(&found, query).into_iter().take(limit);
        let authors = authors.map(|(index, _)| {
            let author = self.books.author(index);
            AuthorHit {
                id: author.number,
                name: self.books.author_name(index, None).to_string(),
                works: self.books.author_works(index).len() as u32,
                born: known_number(author.born),
                photo: is_open_library(author.number),
            }
        });
        Ok(authors.collect())
    }

    /// Everything known about an author. Uses `language`.
    pub fn author(&self, id: u32, options: Options<'_>) -> Result<Author> {
        let language = wanted_language(&self.books, &options)?;
        let index = self.author_index(id)?;
        let author = self.books.author(index);
        let name = self.books.author_name(index, language);
        let person = self.books.person(index);
        let about = self.facts.author(author.number);
        let code = language.map_or("en", |language| self.books.code(language));
        let (bio, translated) = self.bio(author.number, &person, code);
        let bio = filled(bio).or_else(|| owned(about.text_in("bio", code)));
        Ok(Author {
            id: author.number,
            name: name.to_string(),
            work_count: self.books.author_works(index).len() as u32,
            names: aliases(name, &person.names, &about.values("pseudonym")),
            legal_name: owned(about.value("legal_name")),
            born: known_number(author.born),
            died: known_number(author.died),
            birth_date: owned(about.value("born")),
            death_date: owned(about.value("died")),
            birthplace: owned(about.value("birthplace")),
            deathplace: owned(about.value("deathplace")),
            bio,
            translated,
            bios: about
                .all("bio")
                .map(|fact| text(&fact.language, &fact.value))
                .collect(),
            photo: is_open_library(author.number),
            records: records(&person.identifiers),
            identifiers: person.identifiers,
            nationality: all_owned(about, "nationality"),
            occupations: about.occupations(),
            education: all_owned(about, "education"),
            writing_languages: all_owned(about, "writing_language"),
            influences: all_owned(about, "influence"),
            movements: all_owned(about, "movement"),
            awards: awards(about),
            links: links(about),
        })
    }

    /// The books of an author. Uses every option.
    pub fn author_works(&self, id: u32, options: Options<'_>) -> Result<Page> {
        let paging = paging(&options)?;
        let filter = Filter::new(&self.books, &options)?;
        let index = self.author_index(id)?;
        let mut works = self.author_editions(index, filter.language);
        works.retain(|&number| filter.accepts(self, self.books.edition(number)));
        let total = Some(works.len());
        self.sort(&mut works, options.sort);
        Ok(Page {
            total,
            ..self.page(works.into_iter(), paging)
        })
    }

    /// Finds series by name. Uses `language` and `limit`.
    pub fn search_series(
        &self,
        query: &str,
        options: Options<'_>,
    ) -> Result<Vec<SeriesHit>> {
        let limit = limit(&options, DEFAULT_NAMES)?;
        let language = wanted_language(&self.books, &options)?;
        let hits =
            Query::new(&self.books, query.trim()).search(SEARCHED, |_, edition| {
                edition.series().is_some()
                    && language.is_none_or(|wanted| edition.language == wanted)
            });
        let mut seen = HashSet::new();
        let editions = hits.iter().map(|hit| self.books.edition(hit.edition));
        let found = editions.filter_map(|edition| {
            let series = self.series_of(edition)?;
            seen.insert(series.id).then(|| SeriesHit {
                id: series.id,
                name: series.name.to_string(),
                language: self.books.code(edition.language).to_string(),
                volumes: series.volumes.len() as u32,
            })
        });
        Ok(found.take(limit).collect())
    }

    /// A series with its books in reading order. Uses `language`.
    pub fn series(&self, id: u32, options: Options<'_>) -> Result<Series> {
        let language = wanted_language(&self.books, &options)?;
        let group = self.books.group(id).ok_or_else(|| not_found("Series"))?;
        let preferred = language.and_then(|language| self.books.member(group, language));
        let members = self.books.members(group).iter().copied();
        let mut editions = preferred.into_iter().chain(members);
        let series =
            editions.find_map(|number| self.series_of(self.books.edition(number)));
        let series = series.ok_or_else(|| not_found("Series"))?;
        let first = self.books.edition(series.volumes[0].1);
        let volumes = series.volumes.iter();
        let volume = |&(position, number)| Volume {
            book: self.book(number),
            position,
        };
        Ok(Series {
            id: series.id,
            name: series.name.to_string(),
            language: self.books.code(first.language).to_string(),
            works: volumes.map(volume).collect(),
        })
    }

    /// The most read books of a language. Uses every option but `language`. Orders other
    /// than by popularity are of the 2,500 most read.
    pub fn catalogue(&self, language: &str, options: Options<'_>) -> Result<Page> {
        let paging = paging(&options)?;
        let options = Options {
            language: Some(language),
            ..options
        };
        let filter = Filter::new(&self.books, &options)?;
        let language = filter.language.ok_or_else(|| not_found("Language"))?;
        let total = Some(filter.count(self, language));
        let found = filter.browse(self);
        if matches!(options.sort, None | Some(Sort::Popular)) {
            return Ok(Page {
                total,
                ..self.page(found, paging)
            });
        }
        let mut found: Vec<u32> = found.take(MAX_BOOKS).collect();
        self.sort(&mut found, options.sort);
        Ok(Page {
            total,
            ..self.page(found.into_iter(), paging)
        })
    }

    /// Every tag of a language, English by default, with its number of books. Uses
    /// `language`.
    pub fn tags(&self, options: Options<'_>) -> Result<Vec<CatalogueTag>> {
        let language = wanted_language(&self.books, &options)?.unwrap_or(0);
        let tags = self.books.languages[usize::from(language)].tags.iter();
        let mut tags: Vec<_> = tags.filter(|tag| tag.works > 0).collect();
        tags.sort_by_key(|tag| (Reverse(tag.works), &tag.slug));
        let tags = tags.into_iter().map(|tag| CatalogueTag {
            slug: tag.slug.clone(),
            label: tag.label.clone(),
            category: tag.category.clone(),
            works: tag.works,
        });
        Ok(tags.collect())
    }

    /// Every language with its number of books.
    pub fn languages(&self) -> Vec<Language> {
        let languages = self.books.languages.iter().zip(0..);
        let languages = languages.map(|(language, index)| Language {
            code: language.code.clone(),
            name: english_name(&language.code).to_string(),
            works: self.books.listed(index).len() as u32,
        });
        let mut languages: Vec<Language> = languages.collect();
        languages.sort_by_key(|language| Reverse(language.works));
        languages
    }
}

/// The answers of numbered editions and authors.
impl Library {
    /// An edition as lists show it.
    pub fn book(&self, number: u32) -> Book {
        let (edition, card) = self.card(number);
        let authors = self
            .authors(&card)
            .into_iter()
            .map(|(index, name)| AuthorRef {
                id: self.author_number(index),
                name: name.to_string(),
            });
        Book {
            id: self.id(edition),
            language: self.books.code(edition.language).to_string(),
            title: card.title.to_string(),
            subtitle: filled(card.subtitle),
            authors: authors.collect(),
            year: known_year(edition),
            cover: edition.has_cover(),
            stats: (edition.readers > 0).then(|| Stats {
                readers: edition.readers,
                ratings: edition.ratings,
                rating: (edition.ratings > 0).then(|| edition.rating()),
                editions: edition.editions.into(),
            }),
        }
    }

    /// Authors of found books whose name has all words of the query, each once, as number
    /// and name.
    pub fn named_authors(&self, found: &[u32], query: &str) -> Vec<(u32, &str)> {
        let wanted = words(query);
        let mut authors: Vec<(u32, &str)> = Vec::new();
        for &number in found {
            for (author, name) in self.authors(&self.card(number).1) {
                let is_known = authors.iter().any(|(known, _)| *known == author);
                if !is_known && is_named(&wanted, name) {
                    authors.push((author, name));
                }
            }
        }
        authors
    }

    fn list(&self, numbers: &[u32]) -> Vec<Book> {
        numbers.iter().map(|&number| self.book(number)).collect()
    }

    fn page(
        &self,
        numbers: impl Iterator<Item = u32>,
        (skipped, limit): (usize, usize),
    ) -> Page {
        let mut numbers = numbers.skip(skipped);
        let results = numbers.by_ref().take(limit).map(|number| self.book(number));
        let results = results.collect();
        let more = numbers.next().is_some();
        let next = more.then_some((skipped + limit) as u32);
        Page {
            results,
            more,
            next,
            total: None,
        }
    }

    fn sort(&self, numbers: &mut [u32], sort: Option<Sort>) {
        let edition = |number: &u32| self.books.edition(*number);
        let rating = |number: &u32| {
            let edition = edition(number);
            (edition.ratings >= WELL_RATED).then(|| (edition.rating() * 100.0) as u32)
        };
        let title = |number: &u32| self.card(*number).1.title.to_lowercase();
        match sort {
            None | Some(Sort::Popular) => {}
            Some(Sort::Year) => {
                numbers.sort_by_key(|number| edition(number).year.wrapping_sub(1));
            }
            Some(Sort::Newest) => {
                numbers.sort_by_key(|number| Reverse(edition(number).year));
            }
            Some(Sort::Rating) => numbers.sort_by_key(|number| Reverse(rating(number))),
            Some(Sort::Title) => numbers.sort_by_cached_key(title),
        }
    }

    /// The edition of a book in the wanted language.
    fn chosen(&self, id: u32, options: &Options<'_>) -> Result<u32> {
        let language = wanted_language(&self.books, options)?;
        let group = self.books.group(id);
        let number = group.and_then(|group| match language {
            Some(language) => self.books.member(group, language),
            None => Some(self.books.shown(group, None)),
        });
        number.ok_or_else(|| not_found("Work"))
    }

    fn author_index(&self, id: u32) -> Result<u32> {
        self.books
            .author_of_number(id)
            .ok_or_else(|| not_found("Author"))
    }

    fn full_work(&self, number: u32) -> Work {
        let (edition, _) = self.card(number);
        let code = self.books.code(edition.language);
        let (details, _) = self.details(number);
        let about = self.facts.work(self.id(edition));
        let (description, translated) = self.description(edition, &details);
        let members = self.books.members(edition.group).iter().map(|&member| {
            let (edition, card) = self.card(member);
            let language = self.books.code(edition.language).to_string();
            LanguageTitle {
                language,
                title: card.title.to_string(),
            }
        });
        let first_published = about.first("first_published").and_then(|fact| fact.year);
        let count = |field| about.value(field).and_then(|value| value.parse().ok());
        let adaptations = about.all("adaptation").map(|fact| Adaptation {
            title: fact.value.clone(),
            medium: filled(&fact.detail),
            year: fact.year,
        });
        let related = about.all("related_work").map(|fact| RelatedWork {
            title: fact.value.clone(),
            relation: filled(&fact.detail),
        });
        Work {
            book: self.book(number),
            languages: members.collect(),
            description: (!description.is_empty()).then(|| text(code, description)),
            translated,
            descriptions: texts(&details.descriptions, about, "summary"),
            titles: texts(&details.titles, about, "title_translation"),
            original_title: filled(&details.original_title)
                .or_else(|| owned(about.value("original_title"))),
            original_language: owned(about.value("original_language")),
            first_published: first_published
                .filter(|&year| year != i32::from(edition.year)),
            tags: self.work_tags(number, about),
            series: self.series_place(edition),
            translators: translators(&details, about),
            contributors: contributors(&details, about),
            records: records(&details.identifiers),
            isbns: details.isbns.iter().map(|&key| isbn13(key)).collect(),
            editions: details.printings().map(printing).collect(),
            form: owned(about.value("form")),
            audience: owned(about.value("audience")),
            pages: count("page_count"),
            words: count("word_count"),
            narration: owned(about.value("narration")),
            pace: owned(about.value("pace")),
            settings: all_owned(about, "setting_place"),
            periods: all_owned(about, "setting_period"),
            characters: all_owned(about, "main_character"),
            content_notes: all_owned(about, "content_note"),
            adaptations: adaptations.collect(),
            related: related.collect(),
            awards: awards(about),
            links: links(about),
            buy: buy(code, about),
            identifiers: details.identifiers,
        }
    }

    fn work_tags(&self, number: u32, about: &About) -> Vec<Tag> {
        let (edition, card) = self.card(number);
        let own = &self.books.languages[usize::from(edition.language)];
        let known = card.tags.iter().filter_map(|&tag| own.tag(tag));
        let known = known.map(|tag| (tag.slug.clone(), tag.label.clone()));
        let mut tags: Vec<Tag> = known.map(|(slug, label)| Tag { slug, label }).collect();
        for fact in TAG_FIELDS.iter().flat_map(|field| about.all(field)) {
            let slug = slug(&fact.value);
            if !tags.iter().any(|known| known.slug == slug) {
                tags.push(Tag {
                    label: humanized(&slug),
                    slug,
                });
            }
        }
        tags
    }

    fn series_place(&self, edition: &Edition) -> Option<SeriesPlace> {
        let series = self.series_of(edition)?;
        let mut volumes = series.volumes.iter();
        let place = volumes.position(|&(position, _)| position == series.position);
        let volume = |place: Option<usize>| {
            let (_, number) = series.volumes.get(place?)?;
            Some(self.id(self.books.edition(*number)))
        };
        Some(SeriesPlace {
            id: series.id,
            name: series.name.to_string(),
            position: series.position,
            previous: volume(place.and_then(|place| place.checked_sub(1))),
            next: volume(place.map(|place| place + 1)),
        })
    }
}

fn filled(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.to_string())
}

fn owned(text: Option<&str>) -> Option<String> {
    text.map(str::to_string)
}

fn all_owned(about: &About, field: &str) -> Vec<String> {
    about.all(field).map(|fact| fact.value.clone()).collect()
}

fn known_number(number: u32) -> Option<i32> {
    i32::try_from(number).ok().filter(|&number| number > 0)
}

fn known_year(edition: &Edition) -> Option<i32> {
    known_number(edition.year.into())
}

fn is_named(wanted: &[String], name: &str) -> bool {
    let name = words(name);
    wanted
        .iter()
        .all(|word| name.iter().any(|part| part.starts_with(word.as_str())))
}

fn text(language: &str, text: &str) -> Text {
    Text {
        language: language.to_string(),
        text: text.to_string(),
    }
}

/// Texts per language, those of the catalogue first.
fn texts(known: &[(String, String)], about: &About, field: &str) -> Vec<Text> {
    let mut texts: Vec<Text> = known
        .iter()
        .map(|(language, known)| text(language, known))
        .collect();
    for fact in about.all(field) {
        let is_title = field == "title_translation";
        let code = if is_title {
            &fact.detail
        } else {
            &fact.language
        };
        if !code.is_empty() && !texts.iter().any(|known| known.language == *code) {
            texts.push(text(code, &fact.value));
        }
    }
    texts
}

fn translators(details: &Details, about: &About) -> Vec<String> {
    let mut names = details.translators.clone();
    for name in about.values("translator") {
        let lower = name.to_lowercase();
        if !names
            .iter()
            .any(|known| known.to_lowercase().starts_with(&lower))
        {
            names.push(name.to_string());
        }
    }
    names
}

fn contributors(details: &Details, about: &About) -> Vec<Contributor> {
    let contributor = |role: &str, name: &str| Contributor {
        role: role.to_string(),
        name: name.to_string(),
    };
    let known = details.contributors.iter();
    let mut found: Vec<Contributor> =
        known.map(|(role, name)| contributor(role, name)).collect();
    for name in about.values("illustrator") {
        if !found.iter().any(|known| known.name == name) {
            found.push(contributor("illustrator", name));
        }
    }
    found
}

/// Identifiers like `viaf:12345` with the page of each record.
fn records(identifiers: &[String]) -> Vec<Record> {
    let records = identifiers.iter().filter_map(|identifier| {
        let (source, id) = identifier.split_once(':')?;
        Some(Record {
            source: source.to_string(),
            id: id.to_string(),
            url: record_page(source, id).map(|(_, url)| url),
        })
    });
    records.collect()
}

fn printing(printing: Printing<'_>) -> crate::Edition {
    crate::Edition {
        isbn: filled(printing.isbn),
        year: known_number(printing.year),
        publisher: filled(printing.publisher),
        formats: formats(printing.formats).map(str::to_lowercase).collect(),
        language: filled(printing.language),
        price: filled(printing.price),
        list_price: list_price(printing.price),
        cover: (printing.cover > 0).then_some(printing.cover),
        identifier: filled(printing.identifier),
    }
}

/// A price like `GBP 10.99` as amount and currency.
fn list_price(price: &str) -> Option<ListPrice> {
    let (currency, amount) = price.split_once(' ')?;
    let is_price = currency.len() == 3 && amount.parse::<f64>().is_ok();
    is_price.then(|| ListPrice {
        amount: amount.to_string(),
        currency: currency.to_string(),
    })
}

fn awards(about: &About) -> Vec<Award> {
    let awards = about.all("award").map(|fact| Award {
        name: fact.value.clone(),
        result: filled(&fact.detail),
        year: fact.year,
    });
    awards.collect()
}

fn links(about: &About) -> Vec<Link> {
    let link = |(label, url): (&str, &str)| Link {
        label: label.to_string(),
        url: url.to_string(),
    };
    about.links().map(link).collect()
}

fn buy(code: &str, about: &About) -> Vec<Offer> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let offers = offers(code, &about.prices, now.as_secs()).into_iter();
    let offers = offers.map(|offer| Offer {
        store: offer.store.to_string(),
        url: offer.price.url.clone(),
        price: Some(Price {
            amount: offer.price.amount.clone(),
            currency: offer.price.currency.clone(),
            date: offer.date(),
        }),
    });
    offers.collect()
}
