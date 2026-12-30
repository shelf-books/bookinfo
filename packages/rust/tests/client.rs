// Copyright the bookinfo contributors
// SPDX-License-Identifier: MIT

use bookinfo::{Book, Client, Error, Kind, Options, Sort, SuspectOptions};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

type Paths = Arc<Mutex<Vec<String>>>;

fn reply(status: u16, body: &str) -> String {
    let length = body.len();
    format!(
        "HTTP/1.1 {status} Reply\r\nRetry-After: 0\r\nConnection: close\r\n\
        Content-Length: {length}\r\n\r\n{body}"
    )
}

fn serve(replies: Vec<String>) -> (Client, Paths) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let paths = Paths::default();
    let seen = paths.clone();
    std::thread::spawn(move || {
        for reply in replies {
            let mut stream = listener.accept().unwrap().0;
            let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
            let first = lines.next().unwrap().unwrap();
            lines.find(|line| line.as_ref().unwrap().is_empty());
            seen.lock()
                .unwrap()
                .push(first.split(' ').nth(1).unwrap().to_string());
            stream.write_all(reply.as_bytes()).unwrap();
        }
    });
    (Client::new().with_base_url(&address), paths)
}

#[test]
fn calls_build_the_documented_url() {
    let empty = reply(200, r#"{"results": []}"#);
    let changes = r#"{"catalogue": "a", "total": 0, "results": [], "more": false}"#;
    let (client, paths) = serve(vec![
        empty.clone(),
        empty.clone(),
        empty.clone(),
        reply(404, ""),
        reply(404, ""),
        empty.clone(),
        empty.clone(),
        empty.clone(),
        empty.clone(),
        empty.clone(),
        empty,
        reply(200, changes),
    ]);

    let options = Options {
        tag: Some("sci fi"),
        year_to: Some(1970),
        cover: Some(true),
        ..Default::default()
    };
    client.search("dune", options).unwrap();
    client.works(&[1, 2], Options::default()).unwrap();
    let options = Options {
        sort: Some(Sort::Rating),
        page: Some(2),
        ..Default::default()
    };
    client.catalogue("de", options).unwrap();
    client.isbn("0-306/40615 2").unwrap_err();
    client.tag("sci fi").unwrap_err();
    client.similar(4, Options::default()).unwrap();
    client.find_works("ol:OL1W", Options::default()).unwrap();
    client.editions(5, Options::default()).unwrap();
    client.authors(&[1, 2]).unwrap();
    client.find_authors("ol:OL1A").unwrap();
    let missing = client.random(Options::default()).unwrap_err();
    assert!(matches!(missing, Error::Api { status: 404, .. }));
    client.changes(1766500000, Options::default()).unwrap();

    let expected = [
        "/api/v1/search?q=dune&tag=sci%20fi&year_to=1970&cover=true",
        "/api/v1/works?ids=1%2C2",
        "/api/v1/search?q=&language=de&sort=rating&page=2",
        "/api/v1/isbn/0-306%2F40615%202",
        "/api/v1/tags?slug=sci%20fi",
        "/api/v1/recommend?ids=4",
        "/api/v1/works?record=ol%3AOL1W",
        "/api/v1/works/5/editions",
        "/api/v1/authors?ids=1%2C2",
        "/api/v1/authors?record=ol%3AOL1A",
        "/api/v1/search?q=&sort=random&limit=1",
        "/api/v1/changes?since=1766500000",
    ];
    assert_eq!(*paths.lock().unwrap(), expected);
}

#[test]
fn facts_build_the_documented_url() {
    let facts = r#"{"kind": "work", "id": 5, "records": []}"#;
    let found = format!(r#"{{"results": [{facts}]}}"#);
    let suspects = r#"{"checks": {}, "total": 0, "results": [], "next": "20"}"#;
    let bodies = [facts, facts, &found, suspects];
    let (client, paths) = serve(bodies.map(|body| reply(200, body)).to_vec());

    client.facts(Kind::Work, 5, Some("goodreads")).unwrap();
    client.facts(Kind::Series, 5, None).unwrap();
    let found = client.find_facts("wikidata", Kind::Author, "Q1").unwrap();
    let options = SuspectOptions {
        check: Some("birth_dates"),
        cursor: Some("0"),
        ..Default::default()
    };
    let suspects = client.suspects(options).unwrap();

    assert_eq!((found[0].kind, found[0].id), (Kind::Work, 5));
    assert_eq!(suspects.next.as_deref(), Some("20"));
    let expected = [
        "/api/v1/facts/work/5?site=goodreads",
        "/api/v1/facts/series/5",
        "/api/v1/facts?site=wikidata&kind=author&id=Q1",
        "/api/v1/facts/suspects?check=birth_dates&cursor=0",
    ];
    assert_eq!(*paths.lock().unwrap(), expected);
}

#[test]
fn page_addresses_name_their_language() {
    let client = Client::new();
    let book = r#"{"id": 5, "language": "de", "title": "Dune", "authors": []}"#;
    let book: Book = serde_json::from_str(book).unwrap();

    assert_eq!(client.book_url(&book), "https://shlf.bid/book/5/de");
    assert_eq!(client.author_url(7, "en"), "https://shlf.bid/author/7/en");
    assert_eq!(client.series_url(5, "en"), "https://shlf.bid/series/5/en");
}

#[test]
fn lists_and_lookups_return_their_books() {
    let book =
        r#"{"id": 5, "language": "en", "title": "Dune", "authors": [], "cover": true}"#;
    let found = format!(r#"{{"isbn": "9780441172719", "book": {book}}}"#);
    let (client, _) = serve(vec![
        reply(200, &format!(r#"{{"results": [{found}]}}"#)),
        reply(200, &found),
    ]);

    let books = client.isbns(&["0441172717"]).unwrap();
    let dune = client.isbn("0441172717").unwrap();

    assert_eq!(books["9780441172719"], dune);
    assert_eq!((dune.title.as_str(), dune.year), ("Dune", None));
    assert!(
        client
            .cover_url(&dune, 640)
            .unwrap()
            .ends_with("/book/5/en/640.avif")
    );
    assert_eq!(client.cover_url(&bookinfo::Book::default(), 640), None);
    assert!(
        client
            .isbn_cover_url("0-441/1", 640)
            .ends_with("/api/v1/isbn/0-441%2F1/cover?width=640")
    );
}

#[test]
fn isbns_are_checked_and_converted() {
    let forms = r#"{"isbn": "9780306406157", "isbn10": "0306406152"}"#;
    let (client, _) = serve(vec![
        reply(200, &format!(r#"{{"results": [], "missing": [{forms}]}}"#)),
        reply(200, r#"{"results": [], "missing": [], "invalid": ["123"]}"#),
    ]);

    let check = client.check_isbn("0-306-40615-2").unwrap();
    assert!(check.valid);
    assert_eq!(check.isbn13.as_deref(), Some("9780306406157"));
    assert_eq!(check.isbn10.as_deref(), Some("0306406152"));
    assert!(!client.check_isbn("123").unwrap().valid);
}

#[test]
fn failures_carry_status_and_code() {
    let missing = r#"{"error": {"code": "not_found", "message": "nope"}}"#;
    for (status, body, expected) in
        [(404, missing, "not_found"), (400, "<html>", "http_error")]
    {
        let (client, paths) = serve(vec![reply(status, body)]);
        let error = client.languages().unwrap_err();

        let Error::Api {
            status: found,
            code,
            ..
        } = error
        else {
            panic!("{error}")
        };
        assert_eq!((found, code.as_str()), (status, expected));
        assert_eq!(paths.lock().unwrap().len(), 1);
    }

    let (client, _) = serve(vec![reply(200, "<html>")]);
    assert!(matches!(client.languages(), Err(Error::Decode(_))));
}

#[test]
fn temporary_failures_are_retried() {
    let found = reply(200, r#"{"results": []}"#);
    let (client, paths) = serve(vec![reply(503, ""), reply(429, ""), found]);

    assert!(client.languages().unwrap().is_empty());
    assert_eq!(paths.lock().unwrap().len(), 3);
}

#[test]
fn years_before_christ_are_read() {
    let republic = r#"{"id": 1, "language": "en", "title": "Republic", "authors": [],
        "stats": {"readers": 9, "ratings": 2, "rating": 4.5, "editions": 3},
        "first_published": -380}"#;
    let (client, _) = serve(vec![reply(200, republic), reply(200, "{}")]);

    let work = client.work(1, Options::default()).unwrap();
    assert_eq!(work.first_published, Some(-380));
    assert_eq!(work.book.stats.unwrap().rating, Some(4.5));
    assert!(matches!(
        client.work(1, Options::default()),
        Err(Error::Decode(_))
    ));
}

#[test]
fn unreachable_servers_are_network_errors() {
    let client = Client::new()
        .with_base_url("http://127.0.0.1:1")
        .with_retries(0);

    assert!(matches!(client.languages(), Err(Error::Network(_))));
}

#[test]
fn live_api_matches_the_models() {
    let Ok(address) = std::env::var("BOOKINFO_LIVE") else {
        return;
    };
    let client = Client::new().with_base_url(&address);

    let book = client.isbn("978-0-7475-3269-9").unwrap();
    let work = client.work(book.id, Options::default()).unwrap();
    assert!(work.records[0].url.is_some());
    let series = client
        .series(work.series.unwrap().id, Options::default())
        .unwrap();
    let author = client
        .author(work.book.authors[0].id, Options::default())
        .unwrap();

    assert!(book.cover && author.name == "J. K. Rowling");
    assert_eq!(series.works[1].position, 2);

    assert_eq!(client.tag("fantasy").unwrap()[0].category, "genre");
    let found = client.find_works("ol:OL82563W", Options::default());
    assert_eq!(found.unwrap()[0].id, 82563);
    assert!(!client.random(Options::default()).unwrap().title.is_empty());
    let changes = client.changes(0, Options::default()).unwrap();
    assert!(!changes.catalogue.is_empty());
    let editions = client.editions(book.id, Options::default()).unwrap();
    assert!(editions.len() > 1);

    let facts = client.facts(Kind::Author, author.id, None).unwrap();
    let record = &facts.records[0];
    let found = client.find_facts(&record.site, Kind::Author, &record.id);
    assert!(!found.unwrap().is_empty());

    let options = SuspectOptions {
        limit: Some(1),
        ..Default::default()
    };
    assert_eq!(client.suspects(options).unwrap().results.len(), 1);
}
