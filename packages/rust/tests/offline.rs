#![cfg(feature = "offline")]

use bookinfo::offline::{Downloader, Library, search::Query, words::hash, words::words};
use bookinfo::{Error, Options, Sort};
use flate2::{Compression, write::DeflateEncoder, write::GzEncoder};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::{env, fs, panic, process, thread};

const CATALOGUE: &str = "catalogue-2026-11-05";
const FACTS: &str = r#"
{"kind":"work","id":"10","field":"award","value":"Smarties Prize","detail":"won","year":1997}
{"kind":"work","id":"10","field":"main_character","value":"Harry Potter","year":null}
{"kind":"work","id":"10","field":"tag","value":"magic-school","year":null}
{"kind":"work","id":"10","field":"page_count","value":"223","year":null}
{"kind":"work","id":"10","field":"price","value":"12.00","detail":"EUR","store":"Thalia",
 "broken
{"kind":"work","id":"12","field":"summary","value":"Auf Arrakis gibt es Gewürz.","language":"de","year":null}
{"kind":"author","id":"100","field":"born","value":"1965-07-31","year":null}
{"kind":"author","id":"100","field":"pseudonym","value":"Robert Galbraith","year":null}
"#;
const SWEDISH_DUNE: &str = "På Arrakis finns krydda.";

static NUMBER: AtomicU32 = AtomicU32::new(0);

/// A directory of its own, deleted afterwards.
struct Directory(PathBuf);

impl Directory {
    fn new() -> Directory {
        let number = NUMBER.fetch_add(1, Relaxed);
        let name = format!("bookinfo-{}-{number}", process::id());
        let directory = env::temp_dir().join(name);
        fs::create_dir_all(&directory).unwrap();
        Directory(directory)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn files(&self, directory: &str) -> Vec<String> {
        let files = fs::read_dir(self.file(directory)).unwrap();
        let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
        let mut names: Vec<String> = names.collect();
        names.sort();
        names
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(CATALOGUE)
}

fn library() -> Library {
    Library::open(fixture()).unwrap()
}

fn in_language(language: &str) -> Options<'_> {
    Options {
        language: Some(language),
        ..Default::default()
    }
}

fn status<T>(result: bookinfo::Result<T>) -> u16 {
    match result {
        Err(Error::Api { status, .. }) => status,
        Err(error) => panic!("{error}"),
        Ok(_) => 200,
    }
}

#[test]
fn searches_find_titles_authors_and_misspellings() {
    let library = library();
    let first = |query| {
        let found = library.search(query, Options::default()).unwrap();
        found.results.first().map(|book| book.id)
    };
    for query in ["harry potter", "PHILOSOPHER'S ston", "philosofers"] {
        assert_eq!(first(query), Some(10), "{query}");
    }
    assert_eq!(first("dun"), Some(12));
    assert_eq!(first("frank herbert"), Some(12));
    assert_eq!(first("stiftelsen"), Some(13));
    assert_eq!(first("joanne"), Some(10), "another name of the author");
    for query in ["école des sorciers", "Harry Potter à l'école des sorciers"] {
        assert_eq!(first(query), Some(10), "{query}: no edition has this title");
    }
    assert_eq!(first("sorciers xyzzy"), Some(10));
    for query in ["xyzzy", "\"%", "\u{0}"] {
        assert_eq!(first(query), None, "{query}");
    }

    let suggested = library.suggest("rowl", Options::default()).unwrap();
    assert_eq!(
        (suggested[0].kind.as_str(), suggested[0].id),
        ("author", 100)
    );
    let authors = library.search_authors("rowling", Options::default());
    assert_eq!(authors.unwrap()[0].name, "J. K. Rowling");
    let series = library.search_series("harry", Options::default()).unwrap();
    assert_eq!((series[0].id, series[0].volumes), (10, 3));
}

#[test]
fn filters_narrow_lists_and_totals() {
    let library = library();
    let ids = |options| {
        let found = library.search("", options).unwrap().results;
        found.iter().map(|book| book.id).collect::<Vec<_>>()
    };
    let sixties = Options {
        year_from: Some(1960),
        year_to: Some(1970),
        ..Default::default()
    };
    assert_eq!(ids(sixties), [12]);
    let asimov = Options {
        author: Some(102),
        ..Default::default()
    };
    assert_eq!(ids(asimov), [13]);
    let unknown = Options {
        author: Some(999),
        ..Default::default()
    };
    assert_eq!(ids(unknown), [0; 0]);

    let total = |options| library.catalogue("en", options).unwrap().total.unwrap();
    let tagged = |tag| Options {
        tag: Some(tag),
        ..Default::default()
    };
    let tags = library.tags(Options::default()).unwrap();
    let fantasy = tags.iter().find(|tag| tag.slug == "fantasy").unwrap();
    assert_eq!(total(Options::default()), 5);
    assert_eq!(total(tagged("fantasy")), fantasy.works as usize);
    assert_eq!(total(tagged("nothing")), 0);

    for year in [0, 1965, 1997, 40_000] {
        for cover in [None, Some(true), Some(false)] {
            let options = Options {
                year_from: Some(year),
                cover,
                limit: Some(100),
                ..Default::default()
            };
            let page = library.catalogue("en", options).unwrap();
            assert_eq!(page.total, Some(page.results.len()), "{year} {cover:?}");
        }
    }
}

#[test]
fn cursors_walk_a_whole_catalogue() {
    let library = library();
    let sorted = |sort| Options {
        sort: Some(sort),
        ..Default::default()
    };
    for sort in [
        Sort::Popular,
        Sort::Year,
        Sort::Newest,
        Sort::Title,
        Sort::Rating,
    ] {
        let whole = library.catalogue("en", sorted(sort)).unwrap();
        let mut found = Vec::new();
        let mut cursor = Some(0);
        while cursor.is_some() {
            let options = Options {
                limit: Some(2),
                cursor,
                ..sorted(sort)
            };
            let page = library.catalogue("en", options).unwrap();
            assert_eq!(page.more, page.next.is_some());
            found.extend(page.results);
            cursor = page.next;
        }
        assert_eq!(found, whole.results);
        assert_eq!(found.len(), 5);
    }
    let last = Options {
        page: Some(u32::MAX),
        limit: Some(u32::MAX),
        ..Default::default()
    };
    assert!(library.search("harry", last).unwrap().results.is_empty());
}

#[test]
fn books_are_found_by_every_id() {
    let library = library();
    let english = library.work(10, Options::default()).unwrap();
    assert_eq!(library.work(5, Options::default()).unwrap(), english);
    let german = library.work(2_000_010, in_language("de")).unwrap();
    assert_eq!((german.book.id, german.book.language.as_str()), (10, "de"));
    assert_eq!(english.languages, german.languages);

    let place = english.series.unwrap();
    assert_eq!((place.position, place.previous), (1, None));
    let series = library.series(place.id, Options::default()).unwrap();
    assert_eq!(place.next, Some(series.works[1].book.id));
    let book = library.isbn("0-7475-3269-9").unwrap();
    assert_eq!(book, english.book);
    assert_eq!(english.records[1].source, "wikidata");
    assert_eq!(
        english.editions[0].list_price.as_ref().unwrap().currency,
        "GBP"
    );

    let similar = library.similar(12, Options::default()).unwrap();
    assert!(similar.iter().all(|book| book.id != 12));
    let recommended = library.recommend(&[12], Options::default()).unwrap();
    assert!(recommended.iter().all(|book| book.id != 12));
    let works = library.works(&[12, 999, 5], Options::default()).unwrap();
    assert_eq!((works.results.len(), works.missing), (2, vec![999]));
    let isbns = library.isbns(&["9780747532699", "9780306406157", "abc"]);
    assert_eq!(isbns.results[0].book, english.book);
    assert_eq!((isbns.missing.len(), isbns.invalid.len()), (1, 1));
    assert!(library.random(in_language("sv")).unwrap().language == "sv");
}

#[test]
fn errors_are_those_of_the_api() {
    let library = library();
    let nothing = Options::default();
    assert_eq!(status(library.work(999, nothing)), 404);
    assert_eq!(status(library.work(13, in_language("de"))), 404);
    assert_eq!(status(library.work(10, in_language("xx"))), 400);
    assert_eq!(status(library.author(999, nothing)), 404);
    assert_eq!(status(library.series(999, nothing)), 404);
    assert_eq!(status(library.catalogue("xx", nothing)), 400);
    assert_eq!(status(library.catalogue("", nothing)), 404);
    assert_eq!(status(library.isbn("123")), 400);
    assert_eq!(status(library.isbn("9780306406157")), 404);
    for options in [
        Options {
            limit: Some(0),
            ..nothing
        },
        Options {
            page: Some(0),
            ..nothing
        },
    ] {
        assert_eq!(status(library.search("dune", options)), 400);
    }
}

/// The format of `tooling/translate.py`: numbers as differences, then texts, deflated.
fn translations(number: u8, text: &str) -> Vec<u8> {
    let mut deflated = DeflateEncoder::new(Vec::new(), Compression::default());
    deflated.write_all(&[number, text.len() as u8]).unwrap();
    deflated.write_all(text.as_bytes()).unwrap();
    [b"SHLT\x01\0\0\0", deflated.finish().unwrap().as_slice()].concat()
}

#[test]
fn facts_and_translations_complete_the_catalogue() {
    let data = Directory::new();
    let empty = library().with_data(&data.0).unwrap();
    assert!(
        empty
            .work(10, Options::default())
            .unwrap()
            .awards
            .is_empty()
    );

    fs::write(data.file("facts.jsonl"), FACTS).unwrap();
    fs::create_dir(data.file("translations")).unwrap();
    let swedish = data.file("translations/translations-sv.bin");
    fs::write(swedish, translations(12, SWEDISH_DUNE)).unwrap();
    let library = library().with_data(&data.0).unwrap();

    let stone = library.work(10, Options::default()).unwrap();
    assert_eq!(stone.awards[0].result.as_deref(), Some("won"));
    assert_eq!((stone.pages, stone.characters.len()), (Some(223), 1));
    let label = |slug: &str| stone.tags.iter().find(|tag| tag.slug == slug);
    assert_eq!(label("magic-school").unwrap().label, "Magic School");
    let rowling = library.author(100, Options::default()).unwrap();
    assert_eq!(rowling.birth_date.as_deref(), Some("1965-07-31"));
    assert!(
        rowling
            .names
            .contains(&"Robert Galbraith (pseudonym)".to_string())
    );

    let dune = library.work(12, in_language("sv")).unwrap();
    assert_eq!(dune.description.unwrap().text, SWEDISH_DUNE);
    assert!(dune.translated);
    assert_eq!(dune.descriptions[0].language, "de");
}

#[test]
fn answers_are_written_like_those_of_the_api() {
    let library = library();
    let options = Options {
        limit: Some(1),
        ..Default::default()
    };
    let page = json!(library.search("harry", options).unwrap());
    assert_eq!((&page["more"], &page["next"]), (&json!(true), &json!("1")));
    assert!(page.get("total").is_none());

    let work = library.work(13, in_language("sv")).unwrap();
    let written = json!(work);
    let values = written.as_object().unwrap().values();
    assert!(values.clone().all(|value| !value.is_null()));
    let read: bookinfo::Work = serde_json::from_value(written).unwrap();
    assert_eq!(read, work);
    let nothing = json!(library.check_isbn("nothing"));
    assert_eq!(nothing, json!({ "valid": false }));
}

#[test]
fn damaged_databases_are_refused() {
    let directory = Directory::new();
    assert!(matches!(
        Library::open(&directory.0),
        Err(Error::Storage(_))
    ));
    let part = fs::read(fixture().join("books.bin.000")).unwrap();
    let mut other_version = part.clone();
    other_version[4] += 1;
    fs::copy(fixture().join("books.json"), directory.file("books.json")).unwrap();
    for content in [&part[..part.len() - 1], &[], &other_version] {
        fs::write(directory.file("books.bin.000"), content).unwrap();
        assert!(matches!(
            Library::open(&directory.0),
            Err(Error::Storage(_))
        ));
    }
}

/// An edition of the databases the tests write, in the order of popularity.
struct Edition {
    group: u32,
    language: u8,
    title: String,
    author: u32,
}

fn bytes(numbers: &[u32]) -> Vec<u8> {
    numbers
        .iter()
        .flat_map(|number| number.to_le_bytes())
        .collect()
}

/// Lists as the sections of their starts and their items.
fn lists(lists: &[Vec<u32>]) -> [Vec<u8>; 2] {
    let mut starts = vec![0];
    for list in lists {
        starts.push(starts[starts.len() - 1] + list.len() as u32);
    }
    [bytes(&starts), bytes(&lists.concat())]
}

/// Writes a database in English and German. Books have the numbers from 1 as ids, and all
/// authors the same name.
fn write_database(directory: &Path, editions: &[Edition], authors: u32) {
    let numbers = 0..editions.len() as u32;
    let numbers_of = |accepts: &dyn Fn(&Edition) -> bool| -> Vec<u32> {
        let accepted = |number: &u32| accepts(&editions[*number as usize]);
        numbers.clone().filter(accepted).collect()
    };
    let title_words = editions.iter().flat_map(|edition| words(&edition.title));
    let terms: Vec<String> = title_words.collect::<BTreeSet<_>>().into_iter().collect();
    let term = |word: &String| terms.binary_search(word).unwrap() as u8;

    let (mut rows, mut cards) = (Vec::new(), Vec::new());
    for edition in editions {
        let title: Vec<u8> = words(&edition.title).iter().map(term).collect();
        let count = title.len() as u8;
        rows.extend([edition.group + 1, edition.group, cards.len() as u32]);
        rows.extend([0, 0, 0, 0, 0, 0, u32::from(edition.language) << 16, 0]);
        cards.extend([&[count], title.as_slice(), &[count, 0, 0, 0, 1]].concat());
        cards.extend([edition.author as u8, 0, edition.title.len() as u8]);
        cards.extend([edition.title.as_bytes(), &[0, 0]].concat());
    }
    let groups = editions.iter().map(|edition| edition.group + 1).max();
    let groups: Vec<u32> = (0..groups.unwrap()).collect();
    let members = groups.iter().map(|&group| {
        let mut members = numbers_of(&|edition| edition.group == group);
        members.sort_by_key(|&number| editions[number as usize].language);
        members
    });
    let mut works = Vec::new();
    let mut author_rows = Vec::new();
    for author in 0..=authors {
        author_rows.extend([author + 1, author, 0, 0, works.len() as u32, 0, 3, 0]);
        let own = numbers_of(&|edition| edition.author == author);
        let own = own.iter().map(|&number| editions[number as usize].group);
        works.extend(own.collect::<BTreeSet<_>>());
    }

    let [member_starts, members] = lists(&members.collect::<Vec<_>>());
    let listed = [0, 1].map(|language| numbers_of(&|found| found.language == language));
    let [listed_starts, listed] = lists(&listed);
    let postings = terms
        .iter()
        .map(|term| numbers_of(&|edition| words(&edition.title).contains(term)));
    let [posting_starts, postings] = lists(&postings.collect::<Vec<_>>());
    let letters = terms.iter().map(|term| vec![0; term.len()]);
    let [term_starts, _] = lists(&letters.collect::<Vec<_>>());
    let name = "John Murray";
    let credit = [&[0, name.len() as u8], name.as_bytes()].concat();
    let credit_starts: Vec<u32> = (0..=authors)
        .map(|index| index * credit.len() as u32)
        .collect();
    let ids: Vec<u32> = groups
        .iter()
        .flat_map(|&group| [group + 1, group])
        .collect();
    let name_hash = hash("john murray");
    let hashes: Vec<u32> = (0..authors).flat_map(|index| [name_hash, index]).collect();
    let no_details = bytes(&vec![0; editions.len() + 1]);
    let no_people = bytes(&vec![0; authors as usize + 1]);

    let sections = [
        ("meta", b"languages=en,de\n".to_vec()),
        ("editions", bytes(&rows)),
        ("cards", cards),
        ("listed_starts", listed_starts),
        ("listed", listed),
        ("listed_years", vec![0; 2 * editions.len()]),
        ("tag_starts", bytes(&[0; 3])),
        ("tags", vec![]),
        ("tagged_starts", bytes(&[0])),
        ("tagged", vec![]),
        (
            "groups",
            bytes(&groups.iter().map(|group| group + 1).collect::<Vec<_>>()),
        ),
        ("member_starts", member_starts),
        ("members", members),
        ("ids", bytes(&ids)),
        ("isbns", vec![]),
        ("credit_authors", bytes(&(0..authors).collect::<Vec<_>>())),
        ("credit_starts", bytes(&credit_starts)),
        ("credits", credit.repeat(authors as usize)),
        ("credit_hashes", bytes(&hashes)),
        ("series_starts", bytes(&[0])),
        ("series", vec![]),
        ("volume_starts", bytes(&[0])),
        ("volumes", vec![]),
        ("authors", bytes(&author_rows)),
        ("author_works", bytes(&works)),
        ("author_ids", vec![]),
        ("people_starts", no_people),
        ("people", vec![]),
        ("people_dictionary", vec![]),
        ("details_starts", no_details),
        ("details", vec![]),
        ("details_dictionary", vec![]),
        ("term_starts", term_starts),
        ("terms", terms.concat().into_bytes()),
        ("posting_starts", posting_starts),
        ("postings", postings),
        ("prefixes", bytes(&[u32::MAX, u32::MAX, 0])),
        ("prefix_matches", vec![]),
        ("typos", vec![]),
    ];
    let mut head = [b"SHWB".to_vec(), bytes(&[3, sections.len() as u32])].concat();
    let mut body = Vec::new();
    let start = (head.len() + 40 * sections.len()).next_multiple_of(8);
    for (name, content) in sections {
        head.extend(format!("{name:\0<24}").bytes());
        head.extend(((start + body.len()) as u64).to_le_bytes());
        head.extend((content.len() as u64).to_le_bytes());
        body.extend(content);
        body.resize(body.len().next_multiple_of(8), 0);
    }
    head.resize(start, 0);
    let whole = [head, body].concat();
    let index = json!({ "size": whole.len(), "parts": ["books.bin.000"] });
    fs::write(directory.join("books.bin.000"), whole).unwrap();
    fs::write(directory.join("books.json"), index.to_string()).unwrap();
}

#[test]
fn pages_of_a_search_neither_repeat_nor_skip_books() {
    let directory = Directory::new();
    let editions = (0..1000).map(|number| Edition {
        group: number,
        language: 0,
        title: if number < 400 { "River Song" } else { "River" }.to_string(),
        author: 0,
    });
    write_database(&directory.0, &editions.collect::<Vec<_>>(), 1);
    let library = Library::open(&directory.0).unwrap();
    let search = |cursor, limit| {
        let options = Options {
            cursor,
            limit: Some(limit),
            ..Default::default()
        };
        library.search("river", options).unwrap()
    };

    let mut walked = Vec::new();
    let mut cursor = Some(0);
    while cursor.is_some() {
        let page = search(cursor, 50);
        walked.extend(page.results);
        cursor = page.next;
    }
    assert_eq!(walked.len(), 1000);
    assert_eq!(walked, search(None, 2000).results);
    let ids: BTreeSet<u32> = walked.iter().map(|book| book.id).collect();
    assert_eq!(ids.len(), walked.len());
}

#[test]
fn limits_can_be_as_high_as_numbers_go() {
    let library = library();
    let hits = Query::new(&library.books, "dune").search(usize::MAX, |_, _| true);
    assert_eq!(library.id(library.books.edition(hits[0].edition)), 12);
    let dune = hits[0].edition;
    let similar = library.recommended_editions(&[dune], None, usize::MAX);
    assert!(!similar.contains(&dune));
}

#[test]
fn the_most_read_author_of_a_name_counts_in_every_language() {
    let directory = Directory::new();
    let editions = [(1, 1, 1), (0, 0, 0), (1, 0, 1)];
    let editions = editions.map(|(group, language, author)| Edition {
        group,
        language,
        title: "River".to_string(),
        author,
    });
    write_database(&directory.0, &editions, 2);
    let library = Library::open(&directory.0).unwrap();
    assert_eq!(library.books.author_of_name("John Murray"), Some(1));
}

#[test]
fn damaged_records_do_not_ask_for_all_memory() {
    let mut part = fs::read(fixture().join("books.bin.000")).unwrap();
    let magic = [0x28, 0xb5, 0x2f, 0xfd];
    for at in 0..part.len() - 4 {
        if part[at..].starts_with(&magic) {
            part[at + 4] = 0xe0;
            part[at + 5..at + 13].copy_from_slice(&(1_u64 << 46).to_le_bytes());
        }
    }
    let directory = Directory::new();
    fs::copy(fixture().join("books.json"), directory.file("books.json")).unwrap();
    fs::write(directory.file("books.bin.000"), part).unwrap();
    let library = Library::open(&directory.0).unwrap();
    let read = panic::catch_unwind(|| library.books.details(0).description);
    assert!(read.is_err());
}

/// A server with the fixture in three parts, which answers as `answer` says.
#[derive(Clone)]
struct Release {
    files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    requests: Arc<Mutex<Vec<String>>>,
    /// How many bytes to send of each answer before the connection breaks.
    breaks_after: Option<usize>,
    knows_ranges: bool,
}

impl Release {
    fn new(release: &str) -> Release {
        let mut whole = fs::read(fixture().join("books.bin.000")).unwrap();
        // Bytes behind the last section are allowed, so that the parts can be pages.
        whole.resize(5 * 4096 + 100, 0);
        let release = Release {
            files: Arc::default(),
            requests: Arc::default(),
            breaks_after: None,
            knows_ranges: true,
        }
        .with(release, &whole);
        let mut facts = GzEncoder::new(Vec::new(), Compression::default());
        facts.write_all(FACTS.as_bytes()).unwrap();
        release.put("lab.jsonl.gz", facts.finish().unwrap());
        release
    }

    fn with(self, release: &str, whole: &[u8]) -> Release {
        use sha2::{Digest, Sha256};
        let parts = whole.chunks(2 * 4096).zip(0..);
        let names = parts.map(|(part, number)| {
            let name = format!("books.bin.{number:03}");
            self.put(&name, part.to_vec());
            name
        });
        let names: Vec<String> = names.collect();
        let index = json!({
            "format": 3,
            "release": release,
            "size": whole.len(),
            "sha256": format!("{:x}", Sha256::digest(whole)),
            "parts": names,
        });
        self.put("books.json", index.to_string().into_bytes());
        self
    }

    fn put(&self, name: &str, content: Vec<u8>) {
        self.files.lock().unwrap().insert(name.to_string(), content);
    }

    fn change_index(&self, field: &str, value: Value) {
        let mut files = self.files.lock().unwrap();
        let index = files.get_mut("books.json").unwrap();
        let mut changed: Value = serde_json::from_slice(index).unwrap();
        changed[field] = value;
        *index = changed.to_string().into_bytes();
    }

    fn start(&self) -> Downloader {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let release = self.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let release = release.clone();
                thread::spawn(move || release.answer(stream.unwrap()));
            }
        });
        Downloader::new().with_base_url(&address).with_retries(0)
    }

    fn answer(&self, mut stream: TcpStream) -> Option<()> {
        let lines = BufReader::new(stream.try_clone().ok()?).lines();
        let lines: Vec<String> = lines
            .map_while(Result::ok)
            .take_while(|line| !line.is_empty())
            .collect();
        let path = lines.first()?.split(' ').nth(1)?;
        let name = path.split('?').next()?.rsplit('/').next()?.to_string();
        let range = lines.iter().find_map(|line| {
            let lower = line.to_lowercase();
            let start = lower.strip_prefix("range: bytes=")?;
            start.trim_end_matches('-').parse::<usize>().ok()
        });
        let range = range.filter(|_| self.knows_ranges);
        let start = range.unwrap_or(0);
        self.requests
            .lock()
            .unwrap()
            .push(format!("{name} {start}"));
        let content = self.files.lock().unwrap().get(&name).cloned();
        let (status, body) = match &content {
            None => (404, &[][..]),
            Some(content) if range.is_some() && start >= content.len() => (416, &[][..]),
            Some(content) => (if range.is_some() { 206 } else { 200 }, &content[start..]),
        };
        let length = body.len();
        let head = format!(
            "HTTP/1.1 {status} X\r\nConnection: close\r\nContent-Length: {length}\r\n\r\n"
        );
        stream.write_all(head.as_bytes()).ok()?;
        let is_part = name.starts_with("books.bin.");
        let sent = self.breaks_after.filter(|_| is_part).unwrap_or(length);
        stream.write_all(&body[..sent.min(length)]).ok()
    }

    fn requested(&self) -> Vec<String> {
        let mut requests = std::mem::take(&mut *self.requests.lock().unwrap());
        requests.sort();
        requests
    }
}

#[test]
fn downloads_are_complete_current_and_cleaned_up() {
    let directory = Directory::new();
    let release = Release::new("2026-11-05");
    let (seen, size) = (Arc::new(AtomicU64::new(0)), 5 * 4096 + 100);
    let progress = seen.clone();
    let downloader = release
        .start()
        .with_facts()
        .with_progress(move |done, all| {
            assert_eq!(all, size);
            progress.fetch_max(done, Relaxed);
        });

    let library = downloader.download(&directory.0).unwrap();
    assert_eq!(library.isbn("0747532699").unwrap().id, 10);
    let awards = library.work(10, Options::default()).unwrap().awards;
    assert_eq!(awards.len(), 1);
    assert_eq!(seen.load(Relaxed), size);
    assert_eq!(release.requested().len(), 5);
    assert_eq!(directory.files(""), [CATALOGUE, "facts.jsonl"]);
    let files = directory.files(CATALOGUE);
    let parts = ["books.bin.000", "books.bin.001", "books.bin.002"];
    assert_eq!(files, [&parts[..], &["books.json"]].concat());

    downloader.download(&directory.0).unwrap();
    assert_eq!(release.requested(), ["books.json 0"]);

    fs::write(directory.file(CATALOGUE).join("mine.txt"), "").unwrap();
    let newer = Release::new("2026-11-05-1").start();
    newer.download(&directory.0).unwrap();
    assert_eq!(directory.files(CATALOGUE), ["mine.txt"]);
    let opened = Library::open(&directory.0).unwrap();
    assert!(opened.isbn("0747532699").is_ok());
    assert!(
        library.isbn("0747532699").is_ok(),
        "the old one is still open"
    );
}

#[test]
fn broken_connections_are_continued() {
    let directory = Directory::new();
    let release = Release {
        breaks_after: Some(5000),
        ..Release::new("2026-11-05")
    };
    release.start().download(&directory.0).unwrap();
    let requested = release.requested();
    assert!(requested.contains(&"books.bin.000 5000".to_string()));
    assert_eq!(requested.len(), 1 + 2 + 2 + 1);

    let directory = Directory::new();
    let silent = Release {
        breaks_after: Some(0),
        ..Release::new("2026-11-05")
    };
    let failed = silent.start().download(&directory.0);
    assert!(matches!(failed, Err(Error::Network(_))));
}

#[test]
fn interrupted_downloads_keep_what_they_have() {
    let release = Release::new("2026-11-05");
    let parts = release.files.lock().unwrap().clone();
    let first = &parts["books.bin.000"];
    for (knows_ranges, kept, expected) in [
        (true, &first[..3000], &["books.bin.000 3000"][..]),
        (true, &first[..], &["books.bin.000 0", "books.bin.000 8192"]),
        (false, &first[..3000], &["books.bin.000 0"]),
    ] {
        let directory = Directory::new();
        let catalogue = directory.file(CATALOGUE);
        fs::create_dir(&catalogue).unwrap();
        fs::write(catalogue.join("books.json.partial"), &parts["books.json"]).unwrap();
        fs::write(catalogue.join("books.bin.000.partial"), kept).unwrap();
        fs::write(catalogue.join("books.bin.001"), &parts["books.bin.001"]).unwrap();

        let release = Release {
            knows_ranges,
            requests: Arc::default(),
            ..release.clone()
        };
        release.start().download(&directory.0).unwrap();
        let rest = ["books.bin.002 0", "books.json 0"];
        assert_eq!(release.requested(), [expected, &rest].concat());
    }
}

#[test]
fn parts_of_another_build_are_not_mixed_in() {
    let directory = Directory::new();
    let catalogue = directory.file(CATALOGUE);
    fs::create_dir(&catalogue).unwrap();
    fs::write(catalogue.join("books.json"), r#"{"format": 2}"#).unwrap();
    fs::write(catalogue.join("books.bin.000"), "old").unwrap();
    let release = Release::new("2026-11-05");
    release.start().download(&directory.0).unwrap();
    assert!(release.requested().contains(&"books.bin.000 0".to_string()));
}

#[test]
fn wrong_releases_are_refused() {
    let refused = |field: &str, value: Value| {
        let directory = Directory::new();
        let release = Release::new("2026-11-05");
        release.change_index(field, value);
        let result = release.start().download(&directory.0);
        assert!(matches!(result, Err(Error::Storage(_))), "{field}");
        assert!(Library::open(&directory.0).is_err());
    };
    refused("sha256", json!("0"));
    refused("format", json!(4));
    refused("release", json!("../../2026"));
    refused("parts", json!(["books.bin.000/../../x"]));
    refused("parts", json!([]));

    let release = Release::new("2026-11-05");
    release.files.lock().unwrap().remove("books.bin.001");
    let directory = Directory::new();
    assert_eq!(status(release.start().download(&directory.0)), 404);
    release.files.lock().unwrap().remove("books.json");
    assert_eq!(status(release.start().download(&directory.0)), 404);
}
