// Copyright the bookinfo contributors
// SPDX-License-Identifier: MIT

package bookinfo

// Present tells whether an image exists. The API only mentions images that do,
// as true or as their address.
type Present bool

func (p *Present) UnmarshalJSON([]byte) error {
	*p = true
	return nil
}

type AuthorRef struct {
	ID   int    `json:"id"`
	Name string `json:"name"`
}

type Stats struct {
	Readers  int     `json:"readers"`
	Ratings  int     `json:"ratings"`
	Rating   float64 `json:"rating"`
	Editions int     `json:"editions"`
}

type Book struct {
	ID       int         `json:"id"`
	Language string      `json:"language"`
	Title    string      `json:"title"`
	Subtitle string      `json:"subtitle"`
	Authors  []AuthorRef `json:"authors"`
	Year     int         `json:"year"`
	// Cover tells whether [Client.CoverURL] has an image.
	Cover Present `json:"cover"`
	Stats Stats   `json:"stats"`
}

type Text struct {
	Language string `json:"language"`
	Text     string `json:"text"`
}

type Tag struct {
	Slug  string `json:"slug"`
	Label string `json:"label"`
}

type CatalogueTag struct {
	Tag
	Category string `json:"category"`
	Language string `json:"language"`
	Works    int    `json:"work_count"`
}

// TagLanguage is a tag in the catalogue of one language.
type TagLanguage struct {
	Code  string `json:"language"`
	Label string `json:"label"`
	Works int    `json:"work_count"`
}

// TagDetails is a tag in every catalogue, most used first.
type TagDetails struct {
	Slug      string        `json:"slug"`
	Category  string        `json:"category"`
	Languages []TagLanguage `json:"languages"`
}

type Contributor struct {
	Role string `json:"role"`
	Name string `json:"name"`
}

type Link struct {
	Label string `json:"label"`
	URL   string `json:"url"`
}

type Award struct {
	Name   string `json:"name"`
	Result string `json:"result"`
	Year   int    `json:"year"`
}

type Adaptation struct {
	Title  string `json:"title"`
	Medium string `json:"medium"`
	Year   int    `json:"year"`
}

type RelatedWork struct {
	Title    string `json:"title"`
	Relation string `json:"relation"`
}

// SeriesPlace is the place of a book in its series. Previous and Next are the
// work ids of the neighbouring volumes.
type SeriesPlace struct {
	ID       int    `json:"id"`
	Name     string `json:"name"`
	Position int    `json:"position"`
	Previous int    `json:"previous"`
	Next     int    `json:"next"`
}

// Record is the entry of a book or an author in a library or database.
type Record struct {
	Source string `json:"source"` // like "ol", "wikidata" or "viaf"
	ID     string `json:"id"`
	URL    string `json:"url"`
}

type Amount struct {
	Amount   string `json:"amount"`
	Currency string `json:"currency"`
}

type Edition struct {
	ISBN       string   `json:"isbn"`
	Year       int      `json:"year"`
	Publisher  string   `json:"publisher"`
	Formats    []string `json:"formats"`
	Pages      int      `json:"pages"`
	Language   string   `json:"language"`
	Translator string   `json:"translator"`
	Narrator   string   `json:"narrator"`
	// Deprecated: always empty, use ListPrice.
	Price     string  `json:"price"`
	ListPrice *Amount `json:"list_price"`
	// Cover is an Open Library cover id.
	Cover      int    `json:"cover"`
	Identifier string `json:"identifier"`
}

type Price struct {
	Amount   string `json:"amount"`
	Currency string `json:"currency"`
	Date     string `json:"date"`
}

// Offer is a store that sells a book, with the ISO 3166 code of its country.
type Offer struct {
	Store   string `json:"store"`
	Country string `json:"country"`
	URL     string `json:"url"`
	Price   *Price `json:"price"`
}

type LanguageTitle struct {
	Language string `json:"language"`
	Title    string `json:"title"`
}

// Work is a book with everything known about it.
type Work struct {
	Book
	Languages        []LanguageTitle `json:"languages"`
	Description      Text            `json:"description"`
	Translated       bool            `json:"translated"`
	Descriptions     []Text          `json:"descriptions"`
	Titles           []Text          `json:"titles"`
	OriginalTitle    string          `json:"original_title"`
	OriginalLanguage string          `json:"original_language"`
	FirstPublished   int             `json:"first_published"`
	Tags             []Tag           `json:"tags"`
	Series           *SeriesPlace    `json:"series"`
	Translators      []string        `json:"translators"`
	Contributors     []Contributor   `json:"contributors"`
	// Deprecated: always empty, use Records.
	Identifiers  []string      `json:"identifiers"`
	Records      []Record      `json:"records"`
	ISBNs        []string      `json:"isbns"`
	Editions     []Edition     `json:"editions"`
	Form         string        `json:"form"`
	Audience     string        `json:"audience"`
	Pages        int           `json:"pages"`
	Words        int           `json:"words"`
	Narration    string        `json:"narration"`
	Pace         string        `json:"pace"`
	Settings     []string      `json:"settings"`
	Periods      []string      `json:"periods"`
	Characters   []string      `json:"characters"`
	ContentNotes []string      `json:"content_notes"`
	Adaptations  []Adaptation  `json:"adaptations"`
	Related      []RelatedWork `json:"related"`
	Awards       []Award       `json:"awards"`
	Links        []Link        `json:"links"`
	Buy          []Offer       `json:"buy"`
}

// Suggestion is an author or a work, told apart by Kind. Language, Author and
// Year are only set for works.
type Suggestion struct {
	Kind     string `json:"kind"`
	ID       int    `json:"id"`
	Label    string `json:"label"`
	Language string `json:"language"`
	Author   string `json:"author"`
	Year     int    `json:"year"`
}

type ISBNCheck struct {
	Valid  bool   `json:"valid"`
	ISBN13 string `json:"isbn13"`
	ISBN10 string `json:"isbn10"`
}

type SeriesHit struct {
	ID       int    `json:"id"`
	Name     string `json:"name"`
	Language string `json:"language"`
	Volumes  int    `json:"volumes"`
}

type Volume struct {
	Book
	Position int `json:"position"`
}

type Series struct {
	ID       int      `json:"id"`
	Name     string   `json:"name"`
	Language string   `json:"language"`
	Works    []Volume `json:"works"`
}

type AuthorHit struct {
	AuthorRef
	Works int `json:"work_count"`
	Born  int `json:"born"`
	// Photo tells whether [Client.PhotoURL] has an image.
	Photo Present `json:"photo"`
}

// Author is an author with everything known about them.
type Author struct {
	AuthorRef
	WorkCount  int      `json:"work_count"`
	Names      []string `json:"names"`
	LegalName  string   `json:"legal_name"`
	Born       int      `json:"born"`
	Died       int      `json:"died"`
	BirthDate  string   `json:"birth_date"`
	DeathDate  string   `json:"death_date"`
	Birthplace string   `json:"birthplace"`
	Deathplace string   `json:"deathplace"`
	Bio        string   `json:"bio"`
	Translated bool     `json:"translated"`
	Bios       []Text   `json:"bios"`
	// Photo tells whether [Client.PhotoURL] has an image.
	Photo Present `json:"photo"`
	// Deprecated: always empty, use Records.
	Identifiers      []string `json:"identifiers"`
	Records          []Record `json:"records"`
	Nationality      []string `json:"nationality"`
	Occupations      []string `json:"occupations"`
	Education        []string `json:"education"`
	WritingLanguages []string `json:"writing_languages"`
	Influences       []string `json:"influences"`
	Movements        []string `json:"movements"`
	Awards           []Award  `json:"awards"`
	Links            []Link   `json:"links"`
}

type Language struct {
	Code  string `json:"language"`
	Name  string `json:"name"`
	Works int    `json:"work_count"`
}

// Change is an entry that readers corrected.
type Change struct {
	Kind Kind `json:"kind"`
	ID   int  `json:"id"`
	// Changed is the Unix time of the last change.
	Changed int64 `json:"changed"`
}

type Changes struct {
	// Catalogue is the release of the catalogue. A new one can change every entry.
	Catalogue string `json:"catalogue"`
	Total     int    `json:"total"`
	// Results has the oldest change first.
	Results []Change `json:"results"`
	// More tells whether another page follows.
	More bool `json:"more"`
}

type Kind string

const (
	KindWork   Kind = "work"
	KindAuthor Kind = "author"
	KindSeries Kind = "series"
)

type Fact struct {
	Field  string `json:"field"`
	Value  string `json:"value"`
	Detail string `json:"detail"`
	// Sites is the number of independent sites that state it, 0 for derived facts.
	Sites int `json:"sites"`
}

// SiteRecord is one page of one book website.
type SiteRecord struct {
	Site string `json:"site"`
	// ID is the site's own id.
	ID  string `json:"id"`
	URL string `json:"url"`
	// Fetched is the Unix time of the last fetch.
	Fetched int64  `json:"fetched"`
	Facts   []Fact `json:"facts"`
}

// Facts is what book websites state about one entry of the catalogue.
type Facts struct {
	Kind    Kind         `json:"kind"`
	ID      int          `json:"id"`
	Records []SiteRecord `json:"records"`
}

type Suspect struct {
	Kind   Kind   `json:"kind"`
	ID     int    `json:"id"`
	Check  string `json:"check"`
	Detail string `json:"detail"`
}

type Suspects struct {
	// Checks is the number of entries per check, without the filters.
	Checks  map[string]int `json:"checks"`
	Total   int            `json:"total"`
	Results []Suspect      `json:"results"`
	// Next is the Cursor of the next page, "" on the last one.
	Next string `json:"next"`
}
