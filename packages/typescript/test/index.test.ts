// Copyright the bookinfo contributors
// SPDX-License-Identifier: MIT

import assert from 'node:assert/strict';
import { test } from 'node:test';
import { BookInfo, BookInfoError } from '../src/index.ts';

const API = 'https://shlf.bid/api/v1';

type Reply = Response | Error;

const json = (body: unknown, status = 200, headers = {}) =>
  Response.json(body, { status, headers });

const failure = (status: number, code: string, headers = {}) =>
  json({ error: { code, message: 'nope' } }, status, headers);

function clientWith(replies: Reply[], options = {}) {
  const urls: string[] = [];
  const fetch = async (url: unknown) => {
    const reply = replies[Math.min(urls.length, replies.length - 1)]!;
    urls.push(String(url));
    if (reply instanceof Error) throw reply;
    return reply.clone();
  };
  return { books: new BookInfo({ ...options, fetch }), urls };
}

test('calls build the documented url', async () => {
  const { books, urls } = clientWith([json({ results: [], missing: [] })]);

  await books.search('dune', { tag: 'sci fi', yearTo: 1970, cover: true });
  await books.works([1, 2]);
  await books.isbn('0-306/40615 2');
  await books.catalogue('de', { page: 2, sort: 'rating' });
  await books.suggest('tolk', { language: 'de', limit: 5 });
  await books.tag('sci fi');
  await books.search('dune', { limit: 250, cursor: 2500 });
  await books.facts('work', 5, { site: 'goodreads' });
  await books.facts('series', 5);
  await books.findFacts('wikidata', 'author', 'Q1');
  await books.suspects({ check: 'birth_dates', cursor: '20' });
  await books.similar(4, { limit: 3 });
  await books.findWorks('ol:OL1W');
  await books.editions(5, { language: 'de', cursor: 20 });
  await books.authors([1, 2]);
  await books.findAuthors('ol:OL1A');
  await books.changes(1766500000, { limit: 250 });
  await assert.rejects(books.random({ cover: false }), { code: 'not_found' });

  assert.deepEqual(urls, [
    `${API}/search?q=dune&tag=sci+fi&year_to=1970&cover=true`,
    `${API}/works?ids=1%2C2`,
    `${API}/isbn/0-306%2F40615%202`,
    `${API}/search?q=&page=2&sort=rating&language=de`,
    `${API}/suggest?q=tolk&language=de&limit=5`,
    `${API}/tags?slug=sci+fi`,
    `${API}/search?q=dune&limit=250&cursor=2500`,
    `${API}/facts/work/5?site=goodreads`,
    `${API}/facts/series/5`,
    `${API}/facts?site=wikidata&kind=author&id=Q1`,
    `${API}/facts/suspects?check=birth_dates&cursor=20`,
    `${API}/recommend?ids=4&limit=3`,
    `${API}/works?record=ol%3AOL1W`,
    `${API}/works/5/editions?language=de&cursor=20`,
    `${API}/authors?ids=1%2C2`,
    `${API}/authors?record=ol%3AOL1A`,
    `${API}/changes?since=1766500000&limit=250`,
    `${API}/search?q=&cover=false&sort=random&limit=1`,
  ]);
});

test('answers use camel case at every level', async () => {
  const { books } = clientWith([
    json({
      id: 5,
      original_title: 'Dune',
      editions: [{ isbn: '1' }],
      content_notes: ['war'],
    }),
  ]);

  const work = await books.work(5);

  assert.equal(work.originalTitle, 'Dune');
  assert.deepEqual(work.contentNotes, ['war']);
  assert.equal(work.awards, undefined);
});

test('failures reject with a BookInfoError', async () => {
  const cases: [Reply, number, string][] = [
    [failure(404, 'not_found'), 404, 'not_found'],
    [new Response('<html>', { status: 400 }), 400, 'http_error'],
    [json({ error: 'blocked' }, 403), 403, 'http_error'],
    [new Response('<html>'), 200, 'invalid_response'],
    [new TypeError('refused'), 0, 'network_error'],
  ];
  for (const [reply, status, code] of cases) {
    const { books, urls } = clientWith([reply], { retries: 0 });
    await assert.rejects(books.languages(), { name: 'BookInfoError', status, code });
    assert.equal(urls.length, 1);
  }
});

test('temporary failures are retried after the time the server asks for', async () => {
  const wait = { 'retry-after': '0' };
  const { books, urls } = clientWith([
    failure(429, 'rate_limited', wait),
    failure(503, 'unavailable', wait),
    json({ results: [] }),
  ]);

  assert.deepEqual(await books.languages(), []);
  assert.equal(urls.length, 3);
});

test('a custom fetch is called without a receiver', async () => {
  const receivers: unknown[] = [];
  const fetch = async function (this: unknown) {
    receivers.push(this);
    return json({ results: [] });
  };

  await new BookInfo({ fetch }).languages();
  assert.deepEqual(receivers, [undefined]);
});

test('client errors are not retried', async () => {
  const { books, urls } = clientWith([failure(400, 'invalid_parameter')]);

  await assert.rejects(books.search('x', { limit: 99 }), BookInfoError);
  assert.equal(urls.length, 1);
});

test('aborting stops the wait for the next attempt', async () => {
  const { books, urls } = clientWith([
    failure(503, 'unavailable', { 'retry-after': '30' }),
  ]);
  const controller = new AbortController();
  const pending = books.languages({ signal: controller.signal });
  setTimeout(() => controller.abort(), 10);

  await assert.rejects(pending, { name: 'AbortError' });
  assert.equal(urls.length, 1);
});

test('lists and lookups return their books', async () => {
  const book = { id: 5, language: 'en', title: 'Dune', authors: [] };
  const { books } = clientWith([
    json({ results: [{ isbn: '978', book }] }),
    json({ book }),
  ]);

  assert.deepEqual(await books.isbns(['978']), new Map([['978', book]]));
  assert.deepEqual(await books.isbn('978'), book);
});

test('isbns are checked and converted', async () => {
  const isbn = { isbn: '9780306406157', isbn10: '0306406152' };
  const { books } = clientWith([
    json({ results: [], missing: [isbn] }),
    json({ results: [], missing: [], invalid: ['123'] }),
  ]);

  const valid = { valid: true, isbn13: '9780306406157', isbn10: '0306406152' };
  assert.deepEqual(await books.checkIsbn('0-306-40615-2'), valid);
  assert.deepEqual(await books.checkIsbn('123'), { valid: false });
});

test('image urls follow the base url', () => {
  const books = new BookInfo({ baseUrl: 'http://localhost:8080/' });
  const book = { id: 5, language: 'en', title: 'Dune', authors: [] };

  assert.equal(books.coverUrl(book), undefined);
  assert.equal(
    books.coverUrl({ ...book, cover: true }, 640),
    'http://localhost:8080/book/5/en/640.avif',
  );
  assert.equal(
    books.isbnCoverUrl('0-441/1', 640),
    'http://localhost:8080/api/v1/isbn/0-441%2F1/cover?width=640',
  );
});

test('page urls name their language', () => {
  const books = new BookInfo({ baseUrl: 'http://localhost:8080/' });
  const book = { id: 5, language: 'en', title: 'Dune', authors: [] };
  const author = { id: 7, name: 'Frank Herbert' };
  const series = { id: 5, name: 'Dune', language: 'de', volumes: 6 };

  assert.equal(books.bookUrl(book), 'http://localhost:8080/book/5/en');
  assert.equal(books.authorUrl(author), 'http://localhost:8080/author/7/en');
  assert.equal(books.authorUrl(author, 'de'), 'http://localhost:8080/author/7/de');
  assert.equal(books.seriesUrl(series), 'http://localhost:8080/series/5/de');
});

const live = process.env['BOOKINFO_LIVE'];
test('the real api matches the types', { skip: !live }, async () => {
  const books = new BookInfo({ baseUrl: live! });

  const book = await books.isbn('978-0-7475-3269-9');
  const work = await books.work(book.id);
  const series = await books.series(work.series!.id);

  assert.equal(work.authors[0]!.name, 'J. K. Rowling');
  assert.equal(series.works[1]!.position, 2);
  assert.equal((await books.catalogue('en', { limit: 1 })).length, 1);
  assert.ok((await books.tags())[0]!.workCount > 0);
  assert.ok((await books.tag('fantasy'))[0]!.workCount > 0);
  assert.equal((await books.findWorks('ol:OL82563W'))[0]!.id, 82563);
  assert.equal((await books.editions(work.id, { limit: 2 })).length, 2);
  assert.ok((await books.random({ tag: 'fantasy' })).title);
  assert.ok((await books.changes(0)).catalogue);
  assert.equal((await books.checkIsbn('0-306-40615-2')).isbn13, '9780306406157');
  assert.ok(work.records![0]!.url);

  const facts = await books.facts('author', work.authors[0]!.id);
  const record = facts.records[0]!;
  assert.ok(record.facts[0]!.sites >= 0);
  assert.ok((await books.findFacts(record.site, 'author', record.id)).length > 0);
  assert.ok((await books.suspects({ limit: 1 })).results[0]!.check);
});
