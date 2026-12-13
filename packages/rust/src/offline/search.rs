//! Finds books by the words of their titles, authors and series.

use super::{
    books::{Books, CardWords, Edition, TITLE_END},
    words::{Pattern, allowed_typos, typo_hashes, words},
};
use std::{cell::OnceCell, cmp::Reverse, collections::HashSet, ops::Range};

const CANDIDATES: usize = 256;
/// How many times more candidates each further step of a long list ranks.
const GROWTH: usize = 5;
const FEW_MATCHES: usize = 24;
/// How much a search may look up, with reading the words of a book as several lookups.
const LOOKUPS: usize = 10_000;
const CARD_LOOKUPS: usize = 6;
const MAX_WORDS: usize = 16;
const LONG_QUERY: usize = 5;
const MAX_OMITTED: usize = 10;
const MAX_SORTED: usize = 8_000;
const MAX_TYPOS: usize = 12;
const COMMON_WORD: usize = 500;

const EXACT: f64 = 1.0;
const LONG_COMPLETION: f64 = 0.9;
const SHORT_COMPLETION: f64 = 0.75;
const ONE_TYPO: f64 = 0.72;
const TWO_TYPOS: f64 = 0.5;
const ANCHOR: f64 = 0.8;
const AUTHOR_FIELD: f64 = 0.85;

const SAME_TITLE: f64 = 1.0;
const TITLE_START: f64 = 0.5;
const IN_TITLE: f64 = 0.4;
const OTHER_TITLE: f64 = 0.6;
const EXTRA_WORD: f64 = 0.04;
const COVERAGE: f64 = 0.4;
const TITLE_AND_AUTHOR: f64 = 0.5;
const ONLY_AUTHOR: f64 = 1.0;
const SERIES_START: f64 = 0.9;
const POPULARITY: f64 = 0.95;
const COMPANION: f64 = 0.7;
const RELEVANT: f64 = 0.45;

const COMPANIONS: [&str; 24] = [
    "analysis",
    "annual",
    "box",
    "boxed",
    "bundle",
    "calendar",
    "coffret",
    "collection",
    "coloring",
    "companion",
    "gesamtausgabe",
    "guide",
    "integrale",
    "journal",
    "notes",
    "omnibus",
    "planner",
    "quiz",
    "sammelband",
    "set",
    "summary",
    "trilogie",
    "trilogy",
    "workbook",
];

pub struct Hit {
    pub edition: u32,
    pub score: f64,
}

/// One word of the query and what it may stand for in the index.
struct Word<'a> {
    books: &'a Books,
    text: String,
    exact: Option<u32>,
    completions: Range<u32>,
    completion: f64,
    completed: OnceCell<Vec<u32>>,
    typos: Vec<(u32, f64)>,
    rarity: f64,
    uses: usize,
}

struct Match {
    term: Option<u32>,
    value: f64,
    is_completed: bool,
}

pub struct Query<'a> {
    books: &'a Books,
    words: Vec<Word<'a>>,
    wants_companion: bool,
}

/// A position in a sorted list that only moves forward.
struct Steps<'a>(&'a [u32]);

impl Steps<'_> {
    /// Moves to this edition or the next one, which it returns.
    fn reach(&mut self, edition: u32) -> Option<u32> {
        let head = self.0.first().copied();
        if head.is_none_or(|head| head >= edition) {
            return head;
        }
        let mut step = 1;
        while step < self.0.len() && self.0[step] < edition {
            step *= 2;
        }
        let near = &self.0[..self.0.len().min(step + 1)];
        self.0 = &self.0[near.partition_point(|&known| known < edition)..];
        self.0.first().copied()
    }
}

/// The first edition of any list from this one on.
fn next_of(lists: &mut [Steps], edition: u32) -> Option<u32> {
    let heads = lists.iter_mut().filter_map(|list| list.reach(edition));
    heads.min()
}

impl<'a> Query<'a> {
    pub fn new(books: &'a Books, text: &str) -> Query<'a> {
        let mut texts = words(text);
        texts.truncate(MAX_WORDS);
        let wants_companion =
            texts.iter().any(|text| COMPANIONS.contains(&text.as_str()));
        let last = texts.len().saturating_sub(1);
        let words = texts.into_iter().enumerate();
        let words = words.map(|(index, text)| Word::new(books, text, index == last));
        Query {
            books,
            words: words.collect(),
            wants_companion,
        }
    }

    /// The best `limit` books that `accepts` allows, best first, one edition per book. A
    /// higher limit only adds books behind those of a lower one, so that pages fit together.
    /// Tolerates a missing word, typos and then any match only if the words as typed find
    /// too little.
    pub fn search(
        mut self,
        limit: usize,
        accepts: impl Fn(u32, &Edition) -> bool,
    ) -> Vec<Hit> {
        if self.words.is_empty() {
            return Vec::new();
        }
        let mut hits = Vec::new();
        let mut known = HashSet::new();
        let (mut wanted, mut ranked) = (CANDIDATES, 0);
        loop {
            let found = self.candidates(wanted, &accepts);
            let more = self.ranked(&found).into_iter();
            hits.extend(more.filter(|hit| known.insert(self.group(hit))));
            if wanted / 2 >= limit || found.len() == ranked {
                break;
            }
            (wanted, ranked) = (GROWTH * wanted, found.len());
        }
        hits.truncate(limit);
        hits
    }

    fn group(&self, hit: &Hit) -> u32 {
        self.books.edition(hit.edition).group
    }

    /// Editions to rank, about as many as wanted.
    fn candidates(
        &mut self,
        wanted: usize,
        accepts: &impl Fn(u32, &Edition) -> bool,
    ) -> Vec<u32> {
        let is_long = self.words.len() >= LONG_QUERY;
        let enough = if is_long { 1 } else { FEW_MATCHES };
        let mut found = self.with_all(&self.all_words(), wanted, LOOKUPS, accepts);
        if found.len() < enough {
            found.extend(self.without_one(accepts));
            self.words.iter_mut().for_each(Word::add_typos);
            found.extend(self.with_all(&self.all_words(), wanted, LOOKUPS, accepts));
        }
        if found.len() < enough {
            let share = wanted / self.words.len();
            let words = self.words.iter();
            found.extend(words.flat_map(|word| self.with_word(word, share, accepts)));
        }
        found.extend(self.with_title(wanted, accepts));
        found.sort_unstable();
        found.dedup();
        found
    }

    /// Editions with the query as their title, however many more popular ones have its
    /// words.
    fn with_title(
        &self,
        wanted: usize,
        accepts: &impl Fn(u32, &Edition) -> bool,
    ) -> Vec<u32> {
        let title: Vec<&str> = self.words.iter().map(|word| word.text.as_str()).collect();
        let titled = self.books.titled(&title).take(LOOKUPS);
        let accepted =
            titled.filter(|&number| accepts(number, self.books.edition(number)));
        accepted.take(wanted).collect()
    }

    fn all_words(&self) -> Vec<&Word<'a>> {
        self.words.iter().collect()
    }

    /// Editions with all words but any one of them.
    fn without_one(&self, accepts: &impl Fn(u32, &Edition) -> bool) -> Vec<u32> {
        if !(3..=MAX_OMITTED).contains(&self.words.len()) {
            return Vec::new();
        }
        let found = (0..self.words.len()).flat_map(|omitted| {
            let mut others = self.all_words();
            others.remove(omitted);
            self.with_all(&others, FEW_MATCHES, LOOKUPS / self.words.len(), accepts)
        });
        found.collect()
    }

    /// The most popular editions with a word: some with one it starts, some with the word
    /// itself and some with each similar one.
    fn with_word(
        &self,
        word: &Word,
        wanted: usize,
        accepts: &impl Fn(u32, &Edition) -> bool,
    ) -> Vec<u32> {
        let lookups = LOOKUPS / self.words.len();
        let mut found = Vec::new();
        let mut add = |list: &[u32], share: usize| {
            let checked = list.iter().copied().take(lookups / share);
            let accepted =
                checked.filter(|&number| accepts(number, self.books.edition(number)));
            found.extend(accepted.take(wanted / share));
        };
        add(word.most_popular_completed(), 1);
        for (index, list) in word.lists().iter().enumerate() {
            add(list.0, if index == 0 { 1 } else { MAX_TYPOS });
        }
        found.sort_unstable();
        found.dedup();
        found
    }

    /// The most popular editions with all words. All lists are sorted by popularity, so an
    /// edition missing in one lets the others skip to the next one there.
    fn with_all(
        &self,
        words: &[&Word],
        wanted: usize,
        mut lookups: usize,
        accepts: &impl Fn(u32, &Edition) -> bool,
    ) -> Vec<u32> {
        if let [word] = words {
            return self.with_word(word, wanted, accepts);
        }
        let mut words = words.to_vec();
        words.sort_by_key(|word| word.uses);
        let mut lists: Vec<Vec<Steps>> = words.iter().map(|word| word.lists()).collect();
        lists[0].push(Steps(words[0].completed()));
        let per_edition = lists.iter().map(|lists| lists.len().max(1)).sum();

        let mut found = Vec::new();
        let mut card = CardWords::default();
        let mut next = 0;
        while found.len() < wanted && lookups > 0 {
            lookups = lookups.saturating_sub(per_edition);
            let Some(number) = next_of(&mut lists[0], next) else {
                break;
            };
            let mut completions = None;
            next = number;
            for (word, lists) in words.iter().zip(&mut lists).skip(1) {
                let listed = next_of(lists, number);
                if listed != Some(number) && !word.completions.is_empty() {
                    completions = Some(&word.completions);
                } else {
                    next = next.max(listed.unwrap_or(u32::MAX));
                }
            }
            if next > number {
                continue;
            }
            next = number + 1;
            let edition = self.books.edition(number);
            if let Some(completions) = completions {
                lookups = lookups.saturating_sub(CARD_LOOKUPS);
                self.books.read_words(edition, &mut card);
                if !card.all().any(|term| completions.contains(term)) {
                    continue;
                }
            }
            if accepts(number, edition) {
                found.push(number);
            }
        }
        found
    }

    fn ranked(&self, candidates: &[u32]) -> Vec<Hit> {
        self.books.load_cards(candidates);
        let mut scorer = Scorer::new(self);
        let scored = candidates
            .iter()
            .filter_map(|&number| scorer.scored(number));
        let mut scored: Vec<Scored> = scored.collect();
        if !self.wants_companion && scored.iter().any(Scored::is_wanted_title) {
            scored.retain(|found| found.is_named || !found.is_companion);
        }

        scored.sort_unstable_by_key(|found| {
            (found.group, found.is_foreign, found.language)
        });
        let books = scored.chunk_by(|one, other| one.group == other.group);
        let hits = books.map(|editions| Hit {
            edition: editions[0].edition,
            score: editions
                .iter()
                .map(|found| found.score)
                .fold(f64::MIN, f64::max),
        });
        let mut hits: Vec<Hit> = hits.collect();
        hits.sort_unstable_by(|a, b| {
            b.score.total_cmp(&a.score).then(a.edition.cmp(&b.edition))
        });
        let relevant = hits.first().map_or(0.0, |hit| hit.score * RELEVANT);
        hits.retain(|hit| hit.score >= relevant);
        hits
    }
}

struct Scored {
    edition: u32,
    group: u32,
    language: u8,
    score: f64,
    is_companion: bool,
    /// Whether the query has all words of the title, or of a companion's whole title.
    is_named: bool,
    /// Whether words were only found in titles the edition does not have itself.
    is_foreign: bool,
}

impl Scored {
    fn is_wanted_title(&self) -> bool {
        self.is_named && !self.is_companion
    }
}

/// Scores one edition after the other without new memory for each.
struct Scorer<'a> {
    query: &'a Query<'a>,
    rarity: f64,
    card: CardWords,
    matches: Vec<Match>,
    /// The term each word was found as.
    terms: Vec<u32>,
    joined: Vec<u32>,
}

impl<'a> Scorer<'a> {
    fn new(query: &'a Query) -> Scorer<'a> {
        Scorer {
            query,
            rarity: query.words.iter().map(|word| word.rarity).sum(),
            card: CardWords::default(),
            matches: Vec::new(),
            terms: Vec::new(),
            joined: Vec::new(),
        }
    }

    fn scored(&mut self, number: u32) -> Option<Scored> {
        let edition = self.query.books.edition(number);
        self.query.books.read_words(edition, &mut self.card);
        self.matches.clear();
        let words = self.query.words.iter();
        self.matches
            .extend(words.map(|word| word.best_match(&self.card)));
        let score = self.score(edition)?;

        let card = &self.card;
        let is_companion = edition.is_companion();
        let (title, subtitle) = match is_companion {
            true => (card.title.as_slice(), card.subtitle.as_slice()),
            false => (card.main_title(), &[][..]),
        };
        Some(Scored {
            edition: number,
            group: edition.group,
            language: edition.language,
            score,
            is_companion,
            is_named: self.names(title.iter().chain(subtitle)),
            is_foreign: self.is_foreign(),
        })
    }

    fn score(&mut self, edition: &Edition) -> Option<f64> {
        let matches = &self.matches;
        let matched = matches.iter().filter(|found| found.value > 0.0).count();
        let is_anchored = matches.iter().any(|found| found.value >= ANCHOR);
        if matched == 0 || !is_anchored && matched < matches.len() {
            return None;
        }
        let share = matched as f64 / matches.len() as f64;
        let text = matches.iter().zip(&self.query.words);
        let text: f64 = text.map(|(found, word)| found.value * word.rarity).sum();
        let mut score = text / self.rarity * share * share;
        score += POPULARITY * f64::from(edition.popularity) * share;
        score += self.title_score();
        if edition.is_companion() {
            score -= COMPANION;
        }
        if self.is_first_of_series(edition) {
            score += SERIES_START;
        }
        Some(score)
    }

    fn title_score(&mut self) -> f64 {
        let Scorer { card, matches, .. } = self;
        let count = matches.len();
        let confidence =
            matches.iter().map(|found| found.value).sum::<f64>() / count as f64;
        self.terms.clear();
        let terms = matches.iter().map(|found| found.term.unwrap_or(u32::MAX));
        self.terms.extend(terms);
        let is_completed = matches.last().is_some_and(|found| found.is_completed);

        let query = &self.terms;
        let joined = &mut self.joined;
        let articles = &self.query.books.terms.articles;
        let mut value = |label: &[u32], title: &[u32], main: usize| {
            joined.clear();
            joined.extend(label.iter().chain(title).chain(&card.subtitle));
            let length = label.len() + title.len();
            let main = (label.len() + main).min(length);
            same_title(joined, [length, main], query, articles, is_completed)
        };
        let mut best = value(&[], &card.title, card.main_title);
        if !card.alternate.is_empty() {
            let alternate = value(&[], &card.alternate, card.main_alternate);
            best = best.max(OTHER_TITLE * alternate);
        }
        if !card.series.is_empty() {
            let labelled = value(&card.series, &card.title, card.main_title);
            best = best.max(OTHER_TITLE * labelled);
        }

        for title in card.foreign.split(|&term| term == TITLE_END) {
            let is_whole = !is_completed
                && without_article(title, articles) == without_article(query, articles);
            if is_whole && !title.is_empty() {
                best = best.max(OTHER_TITLE * SAME_TITLE);
            }
        }

        let titles = [&card.title, &card.subtitle, &card.alternate, &card.series];
        let in_titles = |term: &&u32| titles.iter().any(|title| title.contains(term));
        let titled = query.iter().filter(in_titles).count();
        let credited = query
            .iter()
            .filter(|term| card.authors.contains(term))
            .count();
        let covered = ((titled + credited) as f64 / count as f64).min(1.0);
        let mut score = best.max(0.0) * confidence + COVERAGE * covered;
        if titled.max(credited) < count && count <= titled + credited {
            score += TITLE_AND_AUTHOR;
        }
        if credited == count && titled < count {
            score += ONLY_AUTHOR * confidence;
        }
        score
    }

    fn is_first_of_series(&self, edition: &Edition) -> bool {
        let Some(series) = edition.series() else {
            return false;
        };
        let query = self.query.words.iter().map(|word| word.exact);
        query.eq(self.card.series.iter().copied().map(Some))
            && self
                .query
                .books
                .volumes(series)
                .first()
                .is_some_and(|[_, group]| *group == edition.group)
    }

    fn is_foreign(&self) -> bool {
        let found = self.matches.iter().filter_map(|found| found.term);
        let is_own = |term| self.card.own().any(|own| *own == term);
        !found.into_iter().all(is_own)
    }

    /// Whether all words of a title, articles aside, are in the query.
    fn names<'t>(&self, title: impl Iterator<Item = &'t u32>) -> bool {
        let articles = &self.query.books.terms.articles;
        let is_found = |term: &u32| {
            let mut matches = self.matches.iter();
            matches.any(|found| found.term == Some(*term))
        };
        let mut has_words = false;
        for term in title {
            let is_word = !articles.contains(term);
            if is_word && !is_found(term) {
                return false;
            }
            has_words |= is_word;
        }
        has_words
    }
}

fn without_article<'a>(title: &'a [u32], articles: &[u32]) -> &'a [u32] {
    match title {
        [first, rest @ ..] if !rest.is_empty() && articles.contains(first) => rest,
        _ => title,
    }
}

/// How well a query is a title. `words` are those of the title, whose whole and whose main
/// part have the given lengths, and of the subtitle.
fn same_title(
    words: &[u32],
    [length, main]: [usize; 2],
    query: &[u32],
    articles: &[u32],
    is_completed: bool,
) -> f64 {
    let is_same = |title: &[u32]| {
        without_article(title, articles) == without_article(query, articles)
    };
    let value = if !is_completed && (is_same(&words[..length]) || is_same(&words[..main]))
    {
        SAME_TITLE
    } else if words[..length].starts_with(query) {
        TITLE_START
    } else if words.windows(query.len()).any(|part| part == query) {
        IN_TITLE
    } else {
        0.0
    };
    value - (EXTRA_WORD * main.saturating_sub(query.len()) as f64).min(0.3)
}

impl<'a> Word<'a> {
    fn new(books: &'a Books, text: String, is_last: bool) -> Word<'a> {
        let terms = &books.terms;
        let exact = terms.find(&text);
        let exact_uses = exact.map_or(0, |term| terms.postings(term).len());
        let completions = if is_last {
            terms.starting_with(&text)
        } else {
            0..0
        };
        let uses = exact_uses.max(terms.postings_of(&completions).len());
        let is_long = text.chars().count() >= 4;
        Word {
            books,
            text,
            exact,
            completions,
            completion: if is_long {
                LONG_COMPLETION
            } else {
                SHORT_COMPLETION
            },
            completed: OnceCell::new(),
            typos: Vec::new(),
            rarity: rarity(books, uses),
            uses,
        }
    }

    /// Adds similar words if this is a rare one.
    fn add_typos(&mut self) {
        if self.uses >= COMMON_WORD || !self.typos.is_empty() {
            return;
        }
        self.typos = similar(self.books, &self.text);
        let terms = &self.books.terms;
        let uses = self
            .typos
            .iter()
            .map(|&(term, _)| terms.postings(term).len());
        self.uses += uses.sum::<usize>();
        self.rarity = rarity(self.books, self.uses);
    }

    fn value(&self, term: u32) -> f64 {
        if Some(term) == self.exact {
            return EXACT;
        }
        if self.completions.contains(&term) {
            return self.completion;
        }
        let typo = self.typos.iter().find(|(known, _)| *known == term);
        typo.map_or(0.0, |&(_, value)| value)
    }

    /// The word of a book that this one stands for best.
    fn best_match(&self, card: &CardWords) -> Match {
        let mut best = (self.exact, 0.0);
        for &term in card.title.iter().chain(&card.alternate).chain(&card.series) {
            let value = self.value(term);
            if value > best.1 {
                best = (Some(term), value);
            }
            if value == EXACT {
                break;
            }
        }
        if best.1 < AUTHOR_FIELD {
            for &term in card.authors.iter().chain(&card.foreign) {
                let value = self.value(term) * AUTHOR_FIELD;
                if value > best.1 {
                    best = (Some(term), value);
                }
            }
        }
        let (term, value) = best;
        let is_completion = |term| self.completions.contains(&term);
        let is_completed = value > 0.0 && term != self.exact;
        Match {
            term,
            value,
            is_completed: is_completed && term.is_some_and(is_completion),
        }
    }

    /// The lists of the word itself and its misspellings; completions are too many.
    fn lists(&self) -> Vec<Steps<'a>> {
        let typos = self.typos.iter().map(|&(term, _)| term);
        let terms = self.exact.into_iter().chain(typos);
        terms
            .map(|term| Steps(self.books.terms.postings(term)))
            .collect()
    }

    /// Editions with a word that starts like this one, most popular first.
    fn completed(&self) -> &[u32] {
        match self.books.terms.postings_of(&self.completions).len() {
            0..=MAX_SORTED => self.sorted_completed(),
            _ => self.most_popular_completed(),
        }
    }

    /// The same, but only the most popular if the index has them.
    fn most_popular_completed(&self) -> &[u32] {
        let most_popular = self.books.terms.common_prefix(&self.completions);
        most_popular.unwrap_or_else(|| self.sorted_completed())
    }

    fn sorted_completed(&self) -> &[u32] {
        self.completed.get_or_init(|| {
            let share = MAX_SORTED / self.completions.len().max(1);
            let lists = self.completions.clone();
            let lists = lists.map(|term| self.books.terms.postings(term));
            let mut found: Vec<u32> = lists
                .flat_map(|list| list.iter().take(share))
                .copied()
                .collect();
            // Stable sorting is faster here: it merges the sorted lists.
            found.sort();
            found.dedup();
            found
        })
    }
}

fn rarity(books: &Books, uses: usize) -> f64 {
    let total = books.editions().len() as f64;
    ((total + 1.0) / (uses as f64 + 1.0)).max(1.0).ln() + 1.0
}

/// Words of the catalogue that differ from `text` by a typo or two.
fn similar(books: &Books, text: &str) -> Vec<(u32, f64)> {
    let allowed = allowed_typos(text);
    if allowed == 0 || text.contains(|character: char| character.is_numeric()) {
        return Vec::new();
    }
    let hashes = typo_hashes(text, allowed).into_iter();
    let mut terms: Vec<u32> = hashes.flat_map(|hash| books.terms.typos(hash)).collect();
    terms.sort_unstable();
    terms.dedup();
    let pattern = Pattern::new(text);
    let near = terms.into_iter().filter_map(|term| {
        let distance = pattern.distance(books.terms.text(term), allowed)?;
        (distance > 0)
            .then(|| (distance, Reverse(books.terms.postings(term).len()), term))
    });
    let mut near: Vec<(usize, Reverse<usize>, u32)> = near.collect();
    near.sort_unstable();
    near.truncate(MAX_TYPOS);
    let value = |distance| if distance == 1 { ONE_TYPO } else { TWO_TYPOS };
    near.into_iter()
        .map(|(distance, _, term)| (term, value(distance)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn titles_are_found_whole_and_without_their_article() {
        let books = Books::open(Path::new("tests/catalogue-2026-11-05")).unwrap();
        let titled = |text: &str| -> Vec<u32> {
            let found = Query::new(&books, text).with_title(10, &|_, _| true);
            let works = found.iter().map(|&number| books.edition(number).work);
            works.collect()
        };
        assert_eq!(titled("Dune"), [12, 12], "in two languages");
        assert_eq!(titled("the dune"), [12, 12]);
        assert!(titled("dun").is_empty());
        assert!(titled("frank herbert").is_empty());
    }
}
