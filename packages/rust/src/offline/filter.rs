use super::{
    answers::invalid,
    books::{Books, COVERED, Edition},
    library::Library,
};
use crate::{Options, Result};
use std::{collections::HashSet, ops::RangeInclusive};

/// How deep lists without a language look into each catalogue.
const MOST_READ: usize = 25_000;
/// How many years are counted at once, few enough for the sum to fit a `u16`.
const COUNTED: usize = 1 << 15;
const LAST_YEAR: u16 = COVERED - 1;

/// The options that narrow a list, in the numbers of the database.
pub struct Filter {
    pub language: Option<u8>,
    author: Option<Option<u32>>,
    /// The number of the tag in each language.
    tags: Option<Vec<Option<u8>>>,
    years: RangeInclusive<u16>,
    cover: Option<bool>,
}

impl Filter {
    pub fn new(books: &Books, options: &Options<'_>) -> Result<Filter> {
        let tag_numbers = |slug| {
            let languages = books.languages.iter();
            let numbers = languages.map(|language| {
                let found = language.tags.iter().position(|tag| tag.slug == slug)?;
                u8::try_from(found).ok()
            });
            numbers.collect()
        };
        let year = |year: u32| year.min(LAST_YEAR.into()) as u16;
        let years = match (options.year_from, options.year_to) {
            (None, None) => 0..=LAST_YEAR,
            (from, to) => year(from.unwrap_or(0).max(1))..=to.map_or(LAST_YEAR, year),
        };
        let tag = options.tag.filter(|tag| !tag.is_empty());
        Ok(Filter {
            language: wanted_language(books, options)?,
            author: options.author.map(|id| books.author_of_number(id)),
            tags: tag.map(tag_numbers),
            years,
            cover: options.cover,
        })
    }

    /// The bits of a year in [`Books::years`] that matter and what they have to be.
    fn cover_bits(&self) -> (u16, u16) {
        match self.cover {
            None => (0, 0),
            Some(false) => (COVERED, 0),
            Some(true) => (COVERED, COVERED),
        }
    }

    pub fn accepts(&self, library: &Library, edition: &Edition) -> bool {
        let is_accepted = self
            .language
            .is_none_or(|wanted| edition.language == wanted)
            && self
                .cover
                .is_none_or(|wanted| edition.has_cover() == wanted)
            && self.years.contains(&edition.year);
        if !is_accepted || self.tags.is_none() && self.author.is_none() {
            return is_accepted;
        }
        let card = library.books.card(edition);
        let has_author = |author: Option<u32>| {
            let credits = card.credits.iter();
            let mut authors = credits.map(|&credit| library.books.credit_author(credit));
            author.is_some_and(|wanted| authors.any(|author| author == wanted))
        };
        let has_tag = |tags: &Vec<Option<u8>>| {
            let tag = tags[usize::from(edition.language)];
            tag.is_some_and(|tag| card.tags.contains(&tag))
        };
        self.author.is_none_or(has_author) && self.tags.as_ref().is_none_or(has_tag)
    }

    /// The editions allowed among the first `depth` of a language, most read first.
    fn listed<'a>(
        &self,
        books: &'a Books,
        language: u8,
        depth: usize,
    ) -> Box<dyn Iterator<Item = u32> + 'a> {
        let (listed, years) = (books.listed(language), books.years(language));
        let (mask, wanted) = self.cover_bits();
        let allowed = self.years.clone();
        let is_accepted = move |year: u16| {
            year & mask == wanted && allowed.contains(&(year & !COVERED))
        };
        let Some(tags) = &self.tags else {
            let all = listed.iter().zip(years).take(depth);
            let all = all.filter(move |&(_, &year)| is_accepted(year));
            return Box::new(all.map(|(&number, _)| number));
        };
        let tagged = self.tagged(books, language, tags);
        let end = tagged.partition_point(|&place| (place as usize) < depth);
        let tagged = tagged[..end].iter().map(|&place| place as usize);
        let tagged = tagged.filter(move |&place| is_accepted(years[place]));
        Box::new(tagged.map(|place| listed[place]))
    }

    fn tagged<'a>(
        &self,
        books: &'a Books,
        language: u8,
        tags: &[Option<u8>],
    ) -> &'a [u32] {
        let language = usize::from(language);
        let tag = tags[language].and_then(|tag| books.languages[language].tag(tag));
        tag.map_or(&[], |tag| books.tagged(tag))
    }

    /// How many books of a language are allowed.
    pub fn count(&self, library: &Library, language: u8) -> usize {
        if self.author.is_some() {
            return self.browse(library).count();
        }
        let years = library.books.years(language);
        let tags = self.tags.as_ref();
        let tagged = tags.map(|tags| self.tagged(&library.books, language, tags));
        if self.cover.is_none() && self.years == (0..=LAST_YEAR) {
            return tagged.map_or(years.len(), <[u32]>::len);
        }
        let (mask, wanted) = self.cover_bits();
        let (from, to) = (*self.years.start(), *self.years.end());
        let is_accepted = |marked: u16| {
            let year = marked & !COVERED;
            (marked & mask == wanted) & (from <= year) & (year <= to)
        };
        // Small sums without branches let the compiler compare many years at once.
        let count = |years: &[u16]| {
            let accepted = years.iter().map(|&year| u16::from(is_accepted(year)));
            usize::from(accepted.sum::<u16>())
        };
        match tagged {
            None => years.chunks(COUNTED).map(count).sum(),
            Some(tagged) => {
                let years = tagged.iter().map(|&place| years[place as usize]);
                years.filter(|&year| is_accepted(year)).count()
            }
        }
    }

    /// The books allowed, most read first. Without a language those among the most read of
    /// each, language by language.
    pub fn browse<'a>(
        &'a self,
        library: &'a Library,
    ) -> Box<dyn Iterator<Item = u32> + 'a> {
        let books = &library.books;
        if let Some(author) = self.author {
            let works =
                author.map(|author| library.author_editions(author, self.language));
            let works = works.unwrap_or_default().into_iter();
            return Box::new(
                works.filter(|&number| self.accepts(library, books.edition(number))),
            );
        }
        if let Some(language) = self.language {
            return self.listed(books, language, usize::MAX);
        }
        let mut seen = HashSet::new();
        let languages = 0..books.languages.len() as u8;
        let found =
            languages.flat_map(|language| self.listed(books, language, MOST_READ));
        Box::new(found.filter(move |&number| seen.insert(books.edition(number).group)))
    }
}

pub fn wanted_language(books: &Books, options: &Options<'_>) -> Result<Option<u8>> {
    let Some(code) = options.language.filter(|code| !code.is_empty()) else {
        return Ok(None);
    };
    let message = "language must be a catalogue code like en or de";
    books
        .language(code)
        .map(Some)
        .ok_or_else(|| invalid(message))
}
