use super::{
    books::{Books, Card, Details, Edition, Person},
    facts::Facts,
    translations::{Translations, listing},
};
use crate::{Error, Result};
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap, HashSet},
    fs, io, iter,
    path::{Path, PathBuf},
    sync::Arc,
};

const SIMILARITY: f32 = 0.7;
const MIN_SIMILARITY: f32 = 0.2;
const RANK_DAMPING: f64 = 10.0;
const FIRST_LIBRARY_NUMBER: u32 = 500_000_000;

/// Every book, searched on this computer.
///
/// It answers like [`Client`](crate::Client) with the calls of the same names, and the
/// methods below them give the parts those answers are made of. Cheap to clone: clones
/// share their data, and each part can be replaced on its own.
///
/// Reading a database that was damaged after its download can panic.
#[derive(Clone)]
pub struct Library {
    pub books: Arc<Books>,
    pub facts: Arc<Facts>,
    pub translations: Arc<Translations>,
}

/// What an id leads to.
pub enum Found {
    /// The number of the book.
    Book(u32),
    /// The id the book has now.
    Moved(u32),
    Missing,
}

pub struct Series<'a> {
    pub name: &'a str,
    pub id: u32,
    pub position: u32,
    /// The volumes as position and edition.
    pub volumes: Vec<(u32, u32)>,
}

/// Whether Open Library gave the number: library records are numbered above.
pub fn is_open_library(number: u32) -> bool {
    (1..FIRST_LIBRARY_NUMBER).contains(&number)
}

/// The newest complete `catalogue-<date>` in a directory.
pub fn newest_catalogue(directory: &Path) -> Option<PathBuf> {
    let complete = catalogues(directory).into_iter();
    complete
        .map(|(_, path)| path)
        .rfind(|path| path.join("books.json").exists())
}

/// The `catalogue-<date>` and `catalogue-<date>-<number>` in a directory, oldest first.
pub(super) fn catalogues(directory: &Path) -> Vec<(Vec<u32>, PathBuf)> {
    let entries = fs::read_dir(directory).into_iter().flatten().flatten();
    let catalogues = entries.filter_map(|entry| {
        let name = entry.file_name().into_string().ok()?;
        Some((release_key(name.strip_prefix("catalogue-")?)?, entry.path()))
    });
    let mut catalogues: Vec<_> = catalogues.collect();
    catalogues.sort();
    catalogues
}

/// The numbers of a release like `2026-12-12`, to compare it with others.
pub(super) fn release_key(release: &str) -> Option<Vec<u32>> {
    release.split('-').map(|part| part.parse().ok()).collect()
}

impl Library {
    /// Opens a catalogue, or the newest one in a directory.
    pub fn open(directory: impl AsRef<Path>) -> Result<Library> {
        let directory = directory.as_ref();
        let newest = newest_catalogue(directory);
        let books = Books::open(newest.as_deref().unwrap_or(directory));
        Ok(Library {
            books: Arc::new(books.map_err(Error::Storage)?),
            facts: Arc::default(),
            translations: Arc::default(),
        })
    }

    /// Adds what was found out since the catalogue was built: researched facts from
    /// `facts.jsonl` and texts from `translations/`. Both may be missing.
    pub fn with_data(self, directory: impl AsRef<Path>) -> Result<Library> {
        let directory = directory.as_ref();
        let facts = match Facts::read(&directory.join("facts.jsonl")) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Facts::default(),
            facts => facts.map_err(Error::Storage)?,
        };
        let translations = directory.join("translations");
        let translations = Translations::read(&translations, &listing(&translations));
        Ok(Library {
            books: self.books,
            facts: Arc::new(facts),
            translations: Arc::new(translations),
        })
    }

    pub fn find(&self, id: u32) -> Found {
        match self.books.group(id) {
            Some(group) if self.books.id(group) == id => Found::Book(group),
            Some(group) => Found::Moved(self.books.id(group)),
            None => Found::Missing,
        }
    }

    pub fn card(&self, number: u32) -> (&Edition, Card<'_>) {
        let edition = self.books.edition(number);
        (edition, self.books.card(edition))
    }

    pub fn id(&self, edition: &Edition) -> u32 {
        self.books.id(edition.group)
    }

    /// The authors of a book as index and name, each once.
    pub fn authors<'a>(&'a self, card: &Card) -> Vec<(u32, &'a str)> {
        let mut authors: Vec<(u32, &str)> = Vec::with_capacity(card.credits.len());
        for &credit in &card.credits {
            let author = self.books.credit_author(credit);
            if !authors.iter().any(|(known, _)| *known == author) {
                authors.push((author, self.books.credit_name(credit)));
            }
        }
        authors
    }

    pub fn first_author<'a>(&'a self, card: &Card) -> &'a str {
        card.credits
            .first()
            .map_or("", |&credit| self.books.credit_name(credit))
    }

    pub fn author_number(&self, index: u32) -> u32 {
        self.books.author(index).number
    }

    /// The details of an edition, completed from the other editions of the book, and the
    /// descriptions of those.
    pub fn details(&self, number: u32) -> (Details, HashMap<u32, String>) {
        let mut details = self.books.details(number);
        let mut descriptions = HashMap::new();
        let group = self.books.edition(number).group;
        for &other in self
            .books
            .members(group)
            .iter()
            .filter(|&&other| other != number)
        {
            let mut more = self.books.details(other);
            descriptions.insert(other, std::mem::take(&mut more.description));
            fill(&mut details, more);
        }
        (details, descriptions)
    }

    /// The books of an author, those with an edition in the wanted language first.
    pub fn author_editions(&self, author: u32, wanted: Option<u8>) -> Vec<u32> {
        let works = self.books.author_works(author).iter();
        let shown = works.map(|&group| self.books.shown(group, wanted));
        let is_wanted = |number: &u32| {
            wanted.is_none_or(|language| self.books.edition(*number).language == language)
        };
        let (mut first, rest): (Vec<u32>, Vec<u32>) = shown.partition(is_wanted);
        first.extend(rest);
        first
    }

    pub fn series_of(&self, edition: &Edition) -> Option<Series<'_>> {
        let series = edition.series()?;
        let volumes = self.books.volumes(series);
        let shown = volumes.iter().map(|&[position, group]| {
            (position, self.books.shown(group, Some(edition.language)))
        });
        Some(Series {
            name: self.books.series_name(series),
            id: self.books.id(volumes[0][1]),
            position: edition.position,
            volumes: shown.collect(),
        })
    }

    /// Well read books with the rarest tags in common, one per author.
    pub fn similar_editions(
        &self,
        number: u32,
        excluded: &[u32],
        limit: usize,
    ) -> Vec<u32> {
        let (edition, card) = self.card(number);
        let language = &self.books.languages[usize::from(edition.language)];
        let mut own = [0.0; 256];
        for &tag in card.tags {
            own[usize::from(tag)] = language.importance(tag);
        }
        let own_norm = own.iter().sum::<f32>().sqrt();
        let others = self.books.popular(edition.language).iter();
        let scored = others
            .filter(|other| other.edition != number)
            .filter_map(|other| {
                let shared: f32 =
                    other.tags.iter().map(|&tag| own[usize::from(tag)]).sum();
                let similarity = shared / (own_norm * other.norm).max(f32::EPSILON);
                let score =
                    SIMILARITY * similarity + (1.0 - SIMILARITY) * other.popularity;
                (similarity >= MIN_SIMILARITY)
                    .then_some((score.to_bits(), Reverse(other.edition)))
            });
        let mut scored: BinaryHeap<(u32, Reverse<u32>)> = scored.collect();

        let mut authors: HashSet<u32> = self
            .authors(&card)
            .into_iter()
            .map(|(author, _)| author)
            .collect();
        let mut titles = HashSet::from([card.title.to_lowercase()]);
        let best = iter::from_fn(|| scored.pop()).map(|(_, Reverse(other))| other);
        let fresh = best.filter(|&other| {
            let (edition, card) = self.card(other);
            let author = card.credits.first();
            let author =
                author.map_or(u32::MAX, |&credit| self.books.credit_author(credit));
            !edition.is_companion()
                && !excluded.contains(&edition.group)
                && authors.insert(author)
                && titles.insert(card.title.to_lowercase())
        });
        fresh.take(limit).collect()
    }

    /// Books similar to several editions, those similar to most of them first.
    pub fn recommended_editions(
        &self,
        seeds: &[u32],
        wanted: Option<u8>,
        limit: usize,
    ) -> Vec<u32> {
        let groups: Vec<u32> = seeds
            .iter()
            .map(|&seed| self.books.edition(seed).group)
            .collect();
        let mut scores: HashMap<u32, (f64, u32)> = HashMap::new();
        for &seed in seeds {
            let similar = self.similar_editions(seed, &groups, limit.saturating_mul(3));
            for (rank, other) in similar.into_iter().enumerate() {
                let group = self.books.edition(other).group;
                let shown =
                    wanted.and_then(|language| self.books.member(group, language));
                let entry = scores.entry(group).or_insert((0.0, shown.unwrap_or(other)));
                entry.0 += 1.0 / (RANK_DAMPING + rank as f64);
            }
        }
        let mut ranked: Vec<(f64, u32)> = scores.into_values().collect();
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut authors = HashSet::new();
        let fresh = ranked
            .into_iter()
            .map(|(_, number)| number)
            .filter(|&number| {
                let credit = self.card(number).1.credits.first().copied();
                authors.insert(credit.map(|credit| self.books.credit_author(credit)))
            });
        fresh.take(limit).collect()
    }

    /// The title, in `code`, of a book another language holds, and whether it is a
    /// machine translation.
    pub fn translated_title(&self, number: u32, code: &str) -> Option<(String, bool)> {
        let edition = self.books.edition(number);
        if self.books.code(edition.language) == code {
            return None;
        }
        let id = self.id(edition);
        let in_code = |titles: Vec<(String, String)>| {
            titles
                .into_iter()
                .find(|(known, _)| known == code)
                .map(|(_, title)| title)
        };
        let details = self.books.details(number);
        let mut researched = self.facts.work(id).all("title_translation");
        let researched = researched.find(|fact| fact.detail == code);
        let real = in_code(details.titles).or(researched.map(|fact| fact.value.clone()));
        let machine = || {
            let finished = self
                .translations
                .get("titles", code, id)
                .map(str::to_string);
            in_code(details.machine_titles).or(finished)
        };
        real.map(|title| (title, false))
            .or_else(|| Some((machine()?, true)))
    }

    /// The description of an edition in its language, and whether a machine translated it.
    /// Longer researched texts come before machine translations.
    pub fn description<'a>(
        &'a self,
        edition: &Edition,
        details: &'a Details,
    ) -> (&'a str, bool) {
        let code = self.books.code(edition.language);
        let researched = self.facts.work(self.id(edition)).text_in("summary", code);
        let own = details.description.as_str();
        if let Some(text) = researched.filter(|text| replaces(text, details)) {
            return (text, false);
        }
        if !own.is_empty() {
            return (own, details.translated);
        }
        let mut written = details
            .descriptions
            .iter()
            .filter(|(known, _)| known == code);
        let written = written.next().map(|found| found.1.as_str());
        if let Some(text) = written.or(researched) {
            return (text, false);
        }
        let translated = self.translations.get("translations", code, edition.work);
        (translated.unwrap_or_default(), translated.is_some())
    }

    /// The bio of an author for a language, and whether a machine translated it.
    pub fn bio<'a>(
        &'a self,
        number: u32,
        person: &'a Person,
        code: &str,
    ) -> (&'a str, bool) {
        let mut stored = person
            .translated_bios
            .iter()
            .filter(|(known, _)| known == code);
        let is_foreign = !person.bio_language.is_empty() && person.bio_language != code;
        let finished = || self.translations.get("bios", code, number);
        let translated = stored.next().map(|(_, bio)| bio.as_str());
        match translated
            .or_else(|| finished().filter(|_| is_foreign || person.bio.is_empty()))
        {
            Some(bio) => (bio, true),
            None => (&person.bio, false),
        }
    }
}

/// Adds what another edition of the same book knows.
fn replaces(researched: &str, details: &Details) -> bool {
    details.translated && researched.len() > details.description.len()
}

fn fill(details: &mut Details, other: Details) {
    let add = |known: &mut Vec<(String, String)>, more: Vec<(String, String)>| {
        for (language, text) in more {
            if !known.iter().any(|(known, _)| *known == language) {
                known.push((language, text));
            }
        }
    };
    add(&mut details.descriptions, other.descriptions);
    add(&mut details.titles, other.titles);
    for identifier in other.identifiers {
        if !details.identifiers.contains(&identifier) {
            details.identifiers.push(identifier);
        }
    }
    for (role, name) in other.contributors {
        let known = details
            .contributors
            .iter()
            .any(|(_, known)| known.starts_with(&name));
        if role != "translator" && !known {
            details.contributors.push((role, name));
        }
    }
    if details.original_title.is_empty() {
        details.original_title = other.original_title;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn researched_texts_replace_shorter_machine_translations_only() {
        let details = |description: &str, translated| {
            let mut details = Details::default();
            details.description = description.to_string();
            details.translated = translated;
            details
        };
        assert!(replaces("A longer text.", &details("A text.", true)));
        assert!(!replaces("A text.", &details("A longer text.", true)));
        assert!(!replaces("A longer text.", &details("A text.", false)));
    }
}
