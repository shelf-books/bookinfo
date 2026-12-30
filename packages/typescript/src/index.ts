// Copyright the bookinfo contributors
// SPDX-License-Identifier: MIT

import { BookInfoError } from './error.ts';
import type {
  Author,
  AuthorHit,
  AuthorRef,
  Book,
  CatalogueTag,
  Changes,
  Edition,
  Facts,
  IsbnCheck,
  Kind,
  Language,
  Series,
  SeriesHit,
  Suggestion,
  Suspects,
  Work,
} from './models.ts';

export * from './error.ts';
export type * from './models.ts';

const RETRY_STATUSES = new Set([0, 429, 502, 503, 504]);
const MAX_RETRY_SECONDS = 30;

export type Sort = 'popular' | 'year' | 'newest' | 'title' | 'rating';

export interface RequestOptions {
  signal?: AbortSignal | undefined;
}

export interface LanguageOptions extends RequestOptions {
  /** Catalogue code like `en` or `de`. */
  language?: string | undefined;
}

export interface LimitOptions extends RequestOptions {
  limit?: number | undefined;
}

export interface PageOptions extends LimitOptions {
  page?: number | undefined;
  /** How many books to skip, instead of `page`. */
  cursor?: number | undefined;
}

export interface Filters {
  /** Author id. */
  author?: number | undefined;
  /** Slug from `tags()`, or several: `ghosts,-romance` leaves out romance. */
  tag?: string | undefined;
  yearFrom?: number | undefined;
  yearTo?: number | undefined;
  /** True for books with a cover, false for books without. */
  cover?: boolean | undefined;
}

export interface SearchOptions extends LanguageOptions, PageOptions, Filters {
  sort?: Sort | 'random' | undefined;
}

export interface RandomOptions extends LanguageOptions, Filters {}
export interface SimilarOptions extends LanguageOptions, LimitOptions {}
export interface ListOptions extends LanguageOptions, PageOptions {}

export interface CatalogueOptions extends PageOptions, Filters {
  sort?: Sort | undefined;
}

export interface AuthorWorksOptions extends LanguageOptions, PageOptions, Filters {
  sort?: Sort | undefined;
}

export interface FactsOptions extends RequestOptions {
  /** Only this site, like `goodreads` or `wikidata`. */
  site?: string | undefined;
}

export interface SuspectOptions extends LimitOptions {
  /** Only this check, like `birth_dates`. */
  check?: string | undefined;
  kind?: 'work' | 'author' | undefined;
  /** `next` of the previous answer. */
  cursor?: string | undefined;
}

export interface ClientOptions {
  baseUrl?: string | undefined;
  /** Milliseconds one attempt may take. */
  timeout?: number | undefined;
  /** Extra attempts after rate limits, outages and network failures. */
  retries?: number | undefined;
  fetch?: typeof fetch | undefined;
}

const snakeCase = (name: string) =>
  name.replace(/[A-Z]/g, (letter) => `_${letter.toLowerCase()}`);

const camelCase = (name: string) =>
  name.replace(/_([a-z])/g, (_, letter: string) => letter.toUpperCase());

function camelKeys(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(camelKeys);
  if (typeof value !== 'object' || value === null) return value;
  return Object.fromEntries(
    Object.entries(value).map(([name, field]) => [camelCase(name), camelKeys(field)]),
  );
}

function queryOf(parameters: object): string {
  const query = new URLSearchParams();
  for (const [name, value] of Object.entries(parameters)) {
    if (value !== undefined) query.set(snakeCase(name), String(value));
  }
  const text = query.toString();
  return text && `?${text}`;
}

function secondsOf(header: string | null): number | undefined {
  const seconds = Number(header ?? NaN);
  return Number.isNaN(seconds) ? undefined : Math.max(seconds, 0);
}

function errorOf(response: Response, body: string): BookInfoError {
  const retryAfter = secondsOf(response.headers.get('retry-after'));
  const status = `HTTP ${response.status}`;
  try {
    const { code = 'http_error', message = status } = JSON.parse(body).error;
    return new BookInfoError(response.status, code, message, { retryAfter });
  } catch {
    return new BookInfoError(response.status, 'http_error', status, { retryAfter });
  }
}

function parse(body: string): unknown {
  try {
    return camelKeys(JSON.parse(body));
  } catch (cause) {
    throw new BookInfoError(200, 'invalid_response', String(cause), { cause });
  }
}

function sleep(seconds: number, signal?: AbortSignal): Promise<void> {
  return new Promise((resolve, reject) => {
    signal?.throwIfAborted();
    const abort = () => {
      clearTimeout(timer);
      reject(signal?.reason);
    };
    const timer = setTimeout(() => {
      signal?.removeEventListener('abort', abort);
      resolve();
    }, seconds * 1000);
    signal?.addEventListener('abort', abort, { once: true });
  });
}

export class BookInfo {
  readonly #baseUrl: string;
  readonly #timeout: number;
  readonly #retries: number;
  readonly #fetch: typeof fetch;

  constructor(options: ClientOptions = {}) {
    this.#baseUrl = (options.baseUrl ?? 'https://shlf.bid').replace(/\/$/, '');
    this.#timeout = options.timeout ?? 10_000;
    this.#retries = options.retries ?? 2;
    this.#fetch = options.fetch ?? ((...request) => fetch(...request));
  }

  async search(query: string, options: SearchOptions = {}): Promise<Book[]> {
    return (await this.#get('/search', options, { q: query })).results;
  }

  async suggest(query: string, options: SimilarOptions = {}): Promise<Suggestion[]> {
    return (await this.#get('/suggest', options, { q: query })).results;
  }

  work(id: number, options: LanguageOptions = {}): Promise<Work> {
    return this.#get(`/works/${id}`, options);
  }

  async works(ids: number[], options: LanguageOptions = {}): Promise<Book[]> {
    return (await this.#get('/works', options, { ids })).results;
  }

  /** The books that an id of another site belongs to, like `ol:OL893414W`. */
  async findWorks(record: string, options: LanguageOptions = {}): Promise<Book[]> {
    return (await this.#get('/works', options, { record })).results;
  }

  async editions(id: number, options: ListOptions = {}): Promise<Edition[]> {
    return (await this.#get(`/works/${id}/editions`, options)).results;
  }

  similar(id: number, options: SimilarOptions = {}): Promise<Book[]> {
    return this.recommend([id], options);
  }

  async recommend(ids: number[], options: SimilarOptions = {}): Promise<Book[]> {
    return (await this.#get('/recommend', options, { ids })).results;
  }

  async random(options: RandomOptions = {}): Promise<Book> {
    const [book] = await this.search('', { ...options, sort: 'random', limit: 1 });
    if (book) return book;
    throw new BookInfoError(404, 'not_found', 'No book matches');
  }

  async isbn(isbn: string, options: RequestOptions = {}): Promise<Book> {
    return (await this.#get(`/isbn/${encodeURIComponent(isbn)}`, options)).book;
  }

  /** Books by ISBN-13, without the ISBNs that are unknown or invalid. */
  async isbns(isbns: string[], options: RequestOptions = {}): Promise<Map<string, Book>> {
    const { results } = await this.#get('/isbn', options, { isbns });
    return new Map(
      results.map((match: { isbn: string; book: Book }) => [match.isbn, match.book]),
    );
  }

  /** Validates any ISBN and converts between ISBN-10 and ISBN-13. */
  async checkIsbn(isbn: string, options: RequestOptions = {}): Promise<IsbnCheck> {
    const { results, missing } = await this.#get('/isbn', options, { isbns: isbn });
    const [found] = [...results, ...missing];
    if (!found) return { valid: false };
    return { valid: true, isbn13: found.isbn, isbn10: found.isbn10 };
  }

  async searchAuthors(query: string, options: PageOptions = {}): Promise<AuthorHit[]> {
    return (await this.#get('/authors', options, { q: query })).results;
  }

  async authors(ids: number[], options: RequestOptions = {}): Promise<AuthorHit[]> {
    return (await this.#get('/authors', options, { ids })).results;
  }

  /** The authors that an id of another site belongs to, like `ol:OL79034A`. */
  async findAuthors(record: string, options: RequestOptions = {}): Promise<AuthorHit[]> {
    return (await this.#get('/authors', options, { record })).results;
  }

  author(id: number, options: LanguageOptions = {}): Promise<Author> {
    return this.#get(`/authors/${id}`, options);
  }

  async authorWorks(id: number, options: AuthorWorksOptions = {}): Promise<Book[]> {
    return (await this.#get(`/authors/${id}/works`, options)).results;
  }

  async searchSeries(query: string, options: ListOptions = {}): Promise<SeriesHit[]> {
    return (await this.#get('/series', options, { q: query })).results;
  }

  series(id: number, options: LanguageOptions = {}): Promise<Series> {
    return this.#get(`/series/${id}`, options);
  }

  /** Most read books of a language. */
  catalogue(language: string, options: CatalogueOptions = {}): Promise<Book[]> {
    return this.search('', { ...options, language });
  }

  async tags(options: LanguageOptions = {}): Promise<CatalogueTag[]> {
    return (await this.#get('/tags', options)).results;
  }

  /** A tag in every language, most used first. */
  async tag(slug: string, options: RequestOptions = {}): Promise<CatalogueTag[]> {
    return (await this.#get('/tags', options, { slug })).results;
  }

  async languages(options: RequestOptions = {}): Promise<Language[]> {
    return (await this.#get('/languages', options)).results;
  }

  /** What readers corrected since a time in Unix seconds. */
  changes(since: number, options: PageOptions = {}): Promise<Changes> {
    return this.#get('/changes', options, { since });
  }

  /** What book websites state about a work, an author or a series. */
  facts(kind: Kind, id: number, options: FactsOptions = {}): Promise<Facts> {
    return this.#get(`/facts/${kind}/${id}`, options);
  }

  /** The entries that a book website's own id belongs to. */
  async findFacts(
    site: string,
    kind: Kind,
    id: string,
    options: RequestOptions = {},
  ): Promise<Facts[]> {
    return (await this.#get('/facts', options, { site, kind, id })).results;
  }

  /** Entries whose facts look wrong. */
  suspects(options: SuspectOptions = {}): Promise<Suspects> {
    return this.#get('/facts/suspects', options);
  }

  bookUrl(book: Book): string {
    return `${this.#baseUrl}/book/${book.id}/${book.language}`;
  }

  authorUrl(author: AuthorRef, language = 'en'): string {
    return `${this.#baseUrl}/author/${author.id}/${language}`;
  }

  seriesUrl(series: Series | SeriesHit): string {
    return `${this.#baseUrl}/series/${series.id}/${series.language}`;
  }

  coverUrl(book: Book, width: 160 | 320 | 640 = 320): string | undefined {
    if (!book.cover) return undefined;
    return `${this.#baseUrl}/book/${book.id}/${book.language}/${width}.avif`;
  }

  /** Redirects to the cover of the book with an ISBN, 404 without one. */
  isbnCoverUrl(isbn: string, width: 160 | 320 | 640 = 320): string {
    const path = `/api/v1/isbn/${encodeURIComponent(isbn)}/cover?width=${width}`;
    return this.#baseUrl + path;
  }

  photoUrl(author: Author | AuthorHit, width: 96 | 192 = 192): string | undefined {
    return author.photo
      ? `${this.#baseUrl}/author/${author.id}/${width}.avif`
      : undefined;
  }

  async #get(path: string, options: RequestOptions, required = {}): Promise<any> {
    const { signal, ...optional } = options;
    const query = queryOf({ ...required, ...optional });
    const url = `${this.#baseUrl}/api/v1${path}${query}`;

    for (let attempt = 0; ; attempt++) {
      try {
        return parse(await this.#download(url, signal));
      } catch (error) {
        const temporary =
          error instanceof BookInfoError && RETRY_STATUSES.has(error.status);
        if (!temporary || attempt >= this.#retries) throw error;
        const seconds = error.retryAfter ?? 2 ** attempt;
        await sleep(Math.min(seconds, MAX_RETRY_SECONDS), signal);
      }
    }
  }

  async #download(url: string, signal?: AbortSignal): Promise<string> {
    const timeout = AbortSignal.timeout(this.#timeout);
    const either = signal ? AbortSignal.any([signal, timeout]) : timeout;
    try {
      const request = this.#fetch;
      const response = await request(url, { signal: either });
      const body = await response.text();
      if (response.ok) return body;
      throw errorOf(response, body);
    } catch (cause) {
      signal?.throwIfAborted();
      if (cause instanceof BookInfoError) throw cause;
      throw new BookInfoError(0, 'network_error', String(cause), { cause });
    }
  }
}

/** Ready to use client with the default options. */
export const bookinfo = new BookInfo();
