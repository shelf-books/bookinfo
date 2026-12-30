// Copyright the bookinfo contributors
// SPDX-License-Identifier: MIT

// Package bookinfo is a client for the free book API of shlf.bid: books,
// authors, series and ISBNs. It needs no API key.
package bookinfo

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"strconv"
	"strings"
	"time"
)

const (
	defaultBaseURL = "https://shlf.bid"
	userAgent      = "bookinfo-go/1.3.0"
)

// Client calls the API. Use [New] to create one. It is safe for concurrent use.
type Client struct {
	BaseURL string
	HTTP    *http.Client
	Retries int // extra attempts after rate limits, outages and network failures
}

// New returns a client with a timeout of 10 seconds and 2 retries.
func New() *Client {
	return &Client{
		BaseURL: defaultBaseURL,
		HTTP:    &http.Client{Timeout: 10 * time.Second},
		Retries: 2,
	}
}

// Search finds books by title, author or ISBN. It uses every option.
func (c *Client) Search(ctx context.Context, query string, options *Options) ([]Book, error) {
	parameters := options.query()
	parameters.Set("q", query)
	return list[Book](ctx, c, "/search", parameters)
}

// Suggest completes the text of a search box. It uses Language and Limit.
func (c *Client) Suggest(
	ctx context.Context, query string, options *Options,
) ([]Suggestion, error) {
	parameters := options.query()
	parameters.Set("q", query)
	return list[Suggestion](ctx, c, "/suggest", parameters)
}

// Work returns everything known about a book. It uses Language.
func (c *Client) Work(ctx context.Context, id int, options *Options) (Work, error) {
	return get[Work](ctx, c, fmt.Sprintf("/works/%d", id), options.query())
}

// Works returns up to 100 books and skips unknown ids. It uses Language.
func (c *Client) Works(ctx context.Context, ids []int, options *Options) ([]Book, error) {
	parameters := options.query()
	parameters.Set("ids", joined(ids))
	return list[Book](ctx, c, "/works", parameters)
}

// FindWorks returns the books that an id of another site belongs to, like
// "ol:OL893414W". It uses Language.
func (c *Client) FindWorks(
	ctx context.Context, record string, options *Options,
) ([]Book, error) {
	parameters := options.query()
	parameters.Set("record", record)
	return list[Book](ctx, c, "/works", parameters)
}

// Editions returns the editions of a book. It uses Language, Limit, Page and Cursor.
func (c *Client) Editions(ctx context.Context, id int, options *Options) ([]Edition, error) {
	return list[Edition](ctx, c, fmt.Sprintf("/works/%d/editions", id), options.query())
}

// Similar returns books like this one. It uses Language and Limit.
func (c *Client) Similar(ctx context.Context, id int, options *Options) ([]Book, error) {
	return c.Recommend(ctx, []int{id}, options)
}

// Recommend returns books like all of up to 10 books. It uses Language and Limit.
func (c *Client) Recommend(ctx context.Context, ids []int, options *Options) ([]Book, error) {
	parameters := options.query()
	parameters.Set("ids", joined(ids))
	return list[Book](ctx, c, "/recommend", parameters)
}

// Random returns a popular book. It uses Language and the filters.
func (c *Client) Random(ctx context.Context, options *Options) (Book, error) {
	parameters := options.query()
	parameters.Set("sort", string(SortRandom))
	parameters.Set("limit", "1")
	books, err := list[Book](ctx, c, "/search", parameters)
	if err != nil {
		return Book{}, err
	}
	if len(books) == 0 {
		return Book{}, &Error{Status: 404, Code: "not_found", Message: "No book matches"}
	}
	return books[0], nil
}

// ISBN returns the book behind an ISBN-10 or ISBN-13, dashes allowed.
func (c *Client) ISBN(ctx context.Context, isbn string) (Book, error) {
	path := "/isbn/" + url.PathEscape(isbn)
	answer, err := get[struct{ Book Book }](ctx, c, path, nil)
	return answer.Book, err
}

// ISBNs returns the books behind up to 100 ISBNs by ISBN-13. Unknown and invalid
// ones are missing from the map.
func (c *Client) ISBNs(ctx context.Context, isbns []string) (map[string]Book, error) {
	type match struct {
		ISBN string
		Book Book
	}
	parameters := url.Values{"isbns": {strings.Join(isbns, ",")}}
	matches, err := list[match](ctx, c, "/isbn", parameters)
	if err != nil {
		return nil, err
	}

	books := make(map[string]Book, len(matches))
	for _, match := range matches {
		books[match.ISBN] = match.Book
	}
	return books, nil
}

// CheckISBN validates any ISBN and converts between ISBN-10 and ISBN-13.
func (c *Client) CheckISBN(ctx context.Context, isbn string) (ISBNCheck, error) {
	type forms struct{ ISBN, ISBN10 string }
	type answer struct{ Results, Missing []forms }
	found, err := get[answer](ctx, c, "/isbn", url.Values{"isbns": {isbn}})
	for _, forms := range append(found.Results, found.Missing...) {
		return ISBNCheck{Valid: true, ISBN13: forms.ISBN, ISBN10: forms.ISBN10}, err
	}
	return ISBNCheck{}, err
}

// SearchAuthors finds authors by name. It uses Limit, Page and Cursor.
func (c *Client) SearchAuthors(
	ctx context.Context, query string, options *Options,
) ([]AuthorHit, error) {
	parameters := options.query()
	parameters.Set("q", query)
	return list[AuthorHit](ctx, c, "/authors", parameters)
}

// Authors returns up to 100 authors and skips unknown ids.
func (c *Client) Authors(ctx context.Context, ids []int) ([]AuthorHit, error) {
	return list[AuthorHit](ctx, c, "/authors", url.Values{"ids": {joined(ids)}})
}

// FindAuthors returns the authors that an id of another site belongs to, like
// "ol:OL79034A".
func (c *Client) FindAuthors(ctx context.Context, record string) ([]AuthorHit, error) {
	return list[AuthorHit](ctx, c, "/authors", url.Values{"record": {record}})
}

// Author returns everything known about an author. It uses Language.
func (c *Client) Author(ctx context.Context, id int, options *Options) (Author, error) {
	return get[Author](ctx, c, fmt.Sprintf("/authors/%d", id), options.query())
}

// AuthorWorks returns the books of an author. It uses the same options as
// [Client.Search], but not [SortRandom].
func (c *Client) AuthorWorks(ctx context.Context, id int, options *Options) ([]Book, error) {
	return list[Book](ctx, c, fmt.Sprintf("/authors/%d/works", id), options.query())
}

// SearchSeries finds series by name. It uses Language, Limit, Page and Cursor.
func (c *Client) SearchSeries(
	ctx context.Context, query string, options *Options,
) ([]SeriesHit, error) {
	parameters := options.query()
	parameters.Set("q", query)
	return list[SeriesHit](ctx, c, "/series", parameters)
}

// Series returns a series with its books in reading order. It uses Language.
func (c *Client) Series(ctx context.Context, id int, options *Options) (Series, error) {
	return get[Series](ctx, c, fmt.Sprintf("/series/%d", id), options.query())
}

// Catalogue returns the most read books of a language. It uses every option but
// Language.
func (c *Client) Catalogue(
	ctx context.Context, language string, options *Options,
) ([]Book, error) {
	parameters := options.query()
	parameters.Set("language", language)
	return list[Book](ctx, c, "/search", parameters)
}

// Tags returns every tag of a language, English by default, with its number of
// books. It uses Language.
func (c *Client) Tags(ctx context.Context, options *Options) ([]CatalogueTag, error) {
	return list[CatalogueTag](ctx, c, "/tags", options.query())
}

// Tag returns the label of a tag and its number of books in every language.
func (c *Client) Tag(ctx context.Context, slug string) (TagDetails, error) {
	type entry struct {
		Category string
		TagLanguage
	}
	entries, err := list[entry](ctx, c, "/tags", url.Values{"slug": {slug}})
	if err != nil {
		return TagDetails{}, err
	}

	tag := TagDetails{Slug: slug}
	for _, entry := range entries {
		tag.Category = entry.Category
		tag.Languages = append(tag.Languages, entry.TagLanguage)
	}
	return tag, nil
}

// Languages returns every language with its number of books.
func (c *Client) Languages(ctx context.Context) ([]Language, error) {
	return list[Language](ctx, c, "/languages", nil)
}

// Changes returns what readers corrected since a time. It uses Limit, Page and Cursor.
func (c *Client) Changes(
	ctx context.Context, since time.Time, options *Options,
) (Changes, error) {
	parameters := options.query()
	parameters.Set("since", strconv.FormatInt(since.Unix(), 10))
	return get[Changes](ctx, c, "/changes", parameters)
}

// Facts returns what book websites state about an entry. An empty site stands for
// every site.
func (c *Client) Facts(ctx context.Context, kind Kind, id int, site string) (Facts, error) {
	query := url.Values{}
	if site != "" {
		query.Set("site", site)
	}
	return get[Facts](ctx, c, fmt.Sprintf("/facts/%s/%d", kind, id), query)
}

// FindFacts returns the entries that a book website's own id belongs to.
func (c *Client) FindFacts(
	ctx context.Context, site string, kind Kind, siteID string,
) ([]Facts, error) {
	query := url.Values{"site": {site}, "kind": {string(kind)}, "id": {siteID}}
	return list[Facts](ctx, c, "/facts", query)
}

// Suspects returns entries whose facts look wrong.
func (c *Client) Suspects(ctx context.Context, options *SuspectOptions) (Suspects, error) {
	return get[Suspects](ctx, c, "/facts/suspects", options.query())
}

// BookURL returns the address of the page of a book in its language.
func (c *Client) BookURL(book Book) string {
	return fmt.Sprintf("%s/book/%d/%s", c.BaseURL, book.ID, book.Language)
}

// AuthorURL returns the address of the page of an author in a language like "en".
func (c *Client) AuthorURL(authorID int, language string) string {
	return fmt.Sprintf("%s/author/%d/%s", c.BaseURL, authorID, language)
}

// SeriesURL returns the address of the page of a series in a language like "en".
func (c *Client) SeriesURL(seriesID int, language string) string {
	return fmt.Sprintf("%s/series/%d/%s", c.BaseURL, seriesID, language)
}

// CoverURL returns the address of an AVIF cover 160, 320 or 640 pixels wide, or
// "" for a book without one.
func (c *Client) CoverURL(book Book, width int) string {
	if !book.Cover {
		return ""
	}
	return fmt.Sprintf("%s/book/%d/%s/%d.avif", c.BaseURL, book.ID, book.Language, width)
}

// ISBNCoverURL returns an address that redirects to the AVIF cover 160, 320 or 640
// pixels wide of the book with an ISBN, or answers 404 without one.
func (c *Client) ISBNCoverURL(isbn string, width int) string {
	return fmt.Sprintf("%s/api/v1/isbn/%s/cover?width=%d", c.BaseURL, url.PathEscape(isbn), width)
}

// PhotoURL returns the address of the AVIF photo 96 or 192 pixels wide of an
// author whose Photo is true.
func (c *Client) PhotoURL(authorID, width int) string {
	return fmt.Sprintf("%s/author/%d/%d.avif", c.BaseURL, authorID, width)
}

func joined(ids []int) string {
	texts := make([]string, len(ids))
	for index, id := range ids {
		texts[index] = strconv.Itoa(id)
	}
	return strings.Join(texts, ",")
}

func list[T any](ctx context.Context, c *Client, path string, query url.Values) ([]T, error) {
	answer, err := get[struct{ Results []T }](ctx, c, path, query)
	return answer.Results, err
}

func get[T any](ctx context.Context, c *Client, path string, query url.Values) (T, error) {
	var answer T
	address := c.BaseURL + "/api/v1" + path
	if len(query) > 0 {
		address += "?" + query.Encode()
	}

	body, err := c.retry(ctx, address)
	if err != nil {
		return answer, err
	}
	if err := json.Unmarshal(body, &answer); err != nil {
		return answer, &Error{Status: 200, Code: "invalid_response", Message: err.Error(), cause: err}
	}
	return answer, nil
}

func (c *Client) retry(ctx context.Context, address string) ([]byte, error) {
	for attempt := 0; ; attempt++ {
		body, err := c.download(ctx, address)

		var failure *Error
		if !errors.As(err, &failure) || !failure.temporary() || attempt >= c.Retries {
			return body, err
		}

		select {
		case <-ctx.Done():
			return nil, ctx.Err()
		case <-time.After(failure.delay(attempt)):
		}
	}
}

func (c *Client) download(ctx context.Context, address string) ([]byte, error) {
	request, err := http.NewRequestWithContext(ctx, http.MethodGet, address, nil)
	if err != nil {
		return nil, err
	}
	request.Header.Set("User-Agent", userAgent)

	response, err := c.HTTP.Do(request)
	if err != nil {
		return nil, networkError(ctx, err)
	}
	defer response.Body.Close()

	body, err := io.ReadAll(response.Body)
	if err != nil {
		return nil, networkError(ctx, err)
	}
	if response.StatusCode != http.StatusOK {
		return nil, apiError(response, body)
	}
	return body, nil
}

func networkError(ctx context.Context, err error) error {
	if ctx.Err() != nil {
		return ctx.Err()
	}
	return &Error{Code: "network_error", Message: err.Error(), cause: err}
}

func apiError(response *http.Response, body []byte) error {
	failure := &Error{
		Status:     response.StatusCode,
		Code:       "http_error",
		Message:    response.Status,
		retryAfter: response.Header.Get("Retry-After"),
	}
	var answer struct {
		Error struct{ Code, Message string }
	}
	if json.Unmarshal(body, &answer) == nil && answer.Error.Code != "" {
		failure.Code, failure.Message = answer.Error.Code, answer.Error.Message
	}
	return failure
}
