// Copyright the bookinfo contributors
// SPDX-License-Identifier: MIT

export interface AuthorRef {
  id: number;
  name: string;
}

export interface Stats {
  readers: number;
  ratings: number;
  /** Average of 5, missing without ratings. */
  rating?: number;
  editions: number;
}

export interface Book {
  id: number;
  language: string;
  title: string;
  subtitle?: string;
  authors: AuthorRef[];
  year?: number;
  /** True when `coverUrl` has an image. */
  cover?: boolean;
  stats?: Stats;
}

export interface Text {
  language: string;
  text: string;
}

export interface Tag {
  slug: string;
  label: string;
}

export interface CatalogueTag extends Tag {
  category: string;
  language: string;
  workCount: number;
}

export interface Contributor {
  role: string;
  name: string;
}

export interface Link {
  label: string;
  url: string;
}

export interface Award {
  name: string;
  result?: string;
  year?: number;
}

export interface Adaptation {
  title: string;
  medium?: string;
  year?: number;
}

export interface RelatedWork {
  title: string;
  relation?: string;
}

export interface SeriesPlace {
  id: number;
  name: string;
  position: number;
  /** Work id of the volume before. */
  previous?: number;
  /** Work id of the volume after. */
  next?: number;
}

/** A record of a book or an author in a library or database. */
export interface LibraryRecord {
  /** Like `ol`, `wikidata` or `viaf`. */
  source: string;
  id: string;
  url?: string;
}

export interface Amount {
  amount: string;
  currency: string;
}

export interface Edition {
  isbn?: string;
  year?: number;
  publisher?: string;
  formats: string[];
  pages?: number;
  language?: string;
  translator?: string;
  narrator?: string;
  listPrice?: Amount;
  /** Open Library cover id. */
  cover?: number;
  identifier?: string;
}

export interface Price {
  amount: string;
  currency: string;
  date: string;
}

export interface Offer {
  store: string;
  /** ISO 3166 code of the country it sells in, like `US`. */
  country?: string;
  url: string;
  price?: Price;
}

export interface LanguageTitle {
  language: string;
  title: string;
}

export interface Work extends Book {
  languages: LanguageTitle[];
  description?: Text;
  /** True when the description is a machine translation. */
  translated?: boolean;
  descriptions?: Text[];
  titles?: Text[];
  originalTitle?: string;
  originalLanguage?: string;
  firstPublished?: number;
  tags?: Tag[];
  series?: SeriesPlace;
  translators?: string[];
  contributors?: Contributor[];
  records?: LibraryRecord[];
  isbns?: string[];
  editions?: Edition[];
  form?: string;
  audience?: string;
  pages?: number;
  words?: number;
  narration?: string;
  pace?: string;
  settings?: string[];
  periods?: string[];
  characters?: string[];
  contentNotes?: string[];
  adaptations?: Adaptation[];
  related?: RelatedWork[];
  awards?: Award[];
  links?: Link[];
  buy?: Offer[];
}

export interface Suggestion {
  kind: 'author' | 'work';
  id: number;
  label: string;
  language?: string;
  author?: string;
  year?: number;
}

export interface IsbnCheck {
  valid: boolean;
  isbn13?: string;
  /** Missing for ISBNs that start with 979. */
  isbn10?: string;
}

export interface SeriesHit {
  id: number;
  name: string;
  language: string;
  volumes: number;
}

export interface Volume extends Book {
  position: number;
}

export interface Series {
  id: number;
  name: string;
  language: string;
  works: Volume[];
}

export interface AuthorHit extends AuthorRef {
  workCount: number;
  born?: number;
  /** True when `photoUrl` has an image. */
  photo?: boolean;
}

export interface Author extends AuthorRef {
  workCount: number;
  names?: string[];
  legalName?: string;
  born?: number;
  died?: number;
  birthDate?: string;
  deathDate?: string;
  birthplace?: string;
  deathplace?: string;
  bio?: string;
  /** True when the bio is a machine translation. */
  translated?: boolean;
  bios?: Text[];
  /** True when `photoUrl` has an image. */
  photo?: boolean;
  records?: LibraryRecord[];
  nationality?: string[];
  occupations?: string[];
  education?: string[];
  writingLanguages?: string[];
  influences?: string[];
  movements?: string[];
  awards?: Award[];
  links?: Link[];
}

export interface Language {
  language: string;
  name: string;
  workCount: number;
}

export type Kind = 'work' | 'author' | 'series';

export interface Change {
  kind: Kind;
  id: number;
  /** Unix seconds of the last change. */
  changed: number;
}

export interface Changes {
  /** Release of the catalogue. A new one can change every entry. */
  catalogue: string;
  total: number;
  /** Oldest change first. */
  results: Change[];
  /** The `cursor` of the next page. */
  next?: string;
}

export interface Fact {
  field: string;
  value: string;
  detail?: string;
  /** Independent sites that state it, 0 for derived facts. */
  sites: number;
}

export interface SiteRecord {
  site: string;
  /** The site's own id. */
  id: string;
  url: string;
  /** Unix seconds of the last fetch. */
  fetched: number;
  facts: Fact[];
}

export interface Facts {
  kind: Kind;
  id: number;
  records: SiteRecord[];
}

export interface Suspect {
  kind: Kind;
  id: number;
  check: string;
  detail: string;
}

export interface Suspects {
  /** Number of entries per check, without the filters. */
  checks: Record<string, number>;
  total: number;
  results: Suspect[];
  /** The `cursor` of the next page. */
  next?: string;
}
