// Copyright the bookinfo contributors
// SPDX-License-Identifier: MIT

package bookinfo

import (
	"context"
	"errors"
	"io"
	"net/http"
	"net/http/httptest"
	"os"
	"slices"
	"strings"
	"testing"
	"time"
)

type reply struct {
	status     int
	body       string
	retryAfter string
}

func serve(t *testing.T, replies ...reply) (*Client, *[]string) {
	t.Helper()
	var paths []string
	handler := func(writer http.ResponseWriter, request *http.Request) {
		next := replies[min(len(paths), len(replies)-1)]
		paths = append(paths, request.URL.RequestURI())
		if next.retryAfter != "" {
			writer.Header().Set("Retry-After", next.retryAfter)
		}
		writer.WriteHeader(next.status)
		_, _ = writer.Write([]byte(next.body))
	}
	server := httptest.NewServer(http.HandlerFunc(handler))
	t.Cleanup(server.Close)

	client := New()
	client.BaseURL = server.URL
	return client, &paths
}

func TestCallsBuildTheDocumentedURL(t *testing.T) {
	client, paths := serve(t, reply{status: 200, body: "{}"})
	ctx := t.Context()

	_, _ = client.Search(ctx, "dune", &Options{Tag: "sci fi", YearTo: 1970, Cover: WithCover})
	_, _ = client.Works(ctx, []int{1, 2}, nil)
	_, _ = client.ISBN(ctx, "0-306/40615 2")
	_, _ = client.Catalogue(ctx, "de", &Options{Page: 2, Sort: SortRating})
	_, _ = client.Catalogue(ctx, "de", &Options{Cursor: 2500})
	_, _ = client.Tag(ctx, "sci fi")
	_, _ = client.Facts(ctx, KindWork, 5, "goodreads")
	_, _ = client.Facts(ctx, KindSeries, 5, "")
	_, _ = client.FindFacts(ctx, "wikidata", KindAuthor, "Q1")
	_, _ = client.Suspects(ctx, &SuspectOptions{Check: "birth_dates", Cursor: "20", Limit: 5})
	_, _ = client.Suspects(ctx, nil)
	_, _ = client.Similar(ctx, 4, &Options{Limit: 3})
	_, _ = client.Random(ctx, &Options{Cover: WithoutCover})
	_, _ = client.CheckISBN(ctx, "0-306")
	_, _ = client.FindWorks(ctx, "ol:OL1W", nil)
	_, _ = client.Editions(ctx, 5, &Options{Language: "de", Cursor: 20})
	_, _ = client.Authors(ctx, []int{1, 2})
	_, _ = client.FindAuthors(ctx, "ol:OL1A")
	_, _ = client.Changes(ctx, time.Unix(1766500000, 0), &Options{Limit: 250})

	expected := []string{
		"/api/v1/search?cover=true&q=dune&tag=sci+fi&year_to=1970",
		"/api/v1/works?ids=1%2C2",
		"/api/v1/isbn/0-306%2F40615%202",
		"/api/v1/search?language=de&page=2&sort=rating",
		"/api/v1/search?cursor=2500&language=de",
		"/api/v1/tags?slug=sci+fi",
		"/api/v1/facts/work/5?site=goodreads",
		"/api/v1/facts/series/5",
		"/api/v1/facts?id=Q1&kind=author&site=wikidata",
		"/api/v1/facts/suspects?check=birth_dates&cursor=20&limit=5",
		"/api/v1/facts/suspects",
		"/api/v1/recommend?ids=4&limit=3",
		"/api/v1/search?cover=false&limit=1&sort=random",
		"/api/v1/isbn?isbns=0-306",
		"/api/v1/works?record=ol%3AOL1W",
		"/api/v1/works/5/editions?cursor=20&language=de",
		"/api/v1/authors?ids=1%2C2",
		"/api/v1/authors?record=ol%3AOL1A",
		"/api/v1/changes?limit=250&since=1766500000",
	}
	if !slices.Equal(*paths, expected) {
		t.Errorf("got %q, want %q", *paths, expected)
	}
}

func TestListsAndLookupsReturnTheirBooks(t *testing.T) {
	book := `{"id": 5, "language": "en", "title": "Dune", "cover": true}`
	match := `{"isbn": "9780441172719", "book": ` + book + `}`
	client, _ := serve(t,
		reply{status: 200, body: `{"results": [` + match + `]}`},
		reply{status: 200, body: match},
	)

	books, err := client.ISBNs(t.Context(), []string{"0441172717"})
	if err != nil || books["9780441172719"].ID != 5 {
		t.Fatalf("got %+v, %v", books, err)
	}

	dune, err := client.ISBN(t.Context(), "0441172717")
	if err != nil || dune.Title != "Dune" {
		t.Fatalf("got %+v, %v", dune, err)
	}
	if cover := client.CoverURL(dune, 640); cover != client.BaseURL+"/book/5/en/640.avif" {
		t.Errorf("got %s", cover)
	}
	if cover := client.CoverURL(Book{ID: 5}, 640); cover != "" {
		t.Errorf("got %s for a book without a cover", cover)
	}
	want := client.BaseURL + "/api/v1/isbn/0-441%2F1/cover?width=640"
	if cover := client.ISBNCoverURL("0-441/1", 640); cover != want {
		t.Errorf("got %s", cover)
	}
}

func TestISBNsAreCheckedAndConverted(t *testing.T) {
	forms := `{"isbn": "9780306406157", "isbn10": "0306406152"}`
	client, _ := serve(t,
		reply{status: 200, body: `{"results": [], "missing": [` + forms + `]}`},
		reply{status: 200, body: `{"results": [], "missing": [], "invalid": ["123"]}`},
	)

	valid, err := client.CheckISBN(t.Context(), "0-306-40615-2")
	if err != nil || valid != (ISBNCheck{true, "9780306406157", "0306406152"}) {
		t.Errorf("got %+v, %v", valid, err)
	}
	invalid, err := client.CheckISBN(t.Context(), "123")
	if err != nil || invalid.Valid {
		t.Errorf("got %+v, %v", invalid, err)
	}
}

func TestATagHasEveryLanguage(t *testing.T) {
	entry := `{"slug": "a", "label": "A", "category": "genre", "language": "de", "work_count": 3}`
	client, _ := serve(t, reply{status: 200, body: `{"results": [` + entry + `]}`})

	tag, err := client.Tag(t.Context(), "a")
	if err != nil || tag.Category != "genre" || tag.Languages[0] != (TagLanguage{"de", "A", 3}) {
		t.Errorf("got %+v, %v", tag, err)
	}
}

func TestPageAddressesNameTheirLanguage(t *testing.T) {
	client := New()
	addresses := map[string]string{
		client.BookURL(Book{ID: 5, Language: "de"}): "https://shlf.bid/book/5/de",
		client.AuthorURL(7, "en"):                   "https://shlf.bid/author/7/en",
		client.SeriesURL(5, "en"):                   "https://shlf.bid/series/5/en",
	}
	for address, expected := range addresses {
		if address != expected {
			t.Errorf("got %s, want %s", address, expected)
		}
	}
}

func TestFailuresCarryStatusAndCode(t *testing.T) {
	cases := map[string]struct {
		reply  reply
		status int
	}{
		"not_found":        {reply{404, `{"error": {"code": "not_found", "message": "nope"}}`, ""}, 404},
		"http_error":       {reply{400, "<html>", ""}, 400},
		"invalid_response": {reply{200, "<html>", ""}, 200},
	}
	for code, test := range cases {
		t.Run(code, func(t *testing.T) {
			client, paths := serve(t, test.reply)
			_, err := client.Languages(t.Context())

			var failure *Error
			if !errors.As(err, &failure) || failure.Code != code || failure.Status != test.status {
				t.Errorf("got %v", err)
			}
			if len(*paths) != 1 {
				t.Errorf("got %d requests, want 1", len(*paths))
			}
		})
	}
}

func TestTemporaryFailuresAreRetried(t *testing.T) {
	client, paths := serve(t,
		reply{status: 503, retryAfter: "0"},
		reply{status: 429, retryAfter: "0"},
		reply{status: 200, body: `{"results": [{"language": "en"}]}`},
	)

	languages, err := client.Languages(t.Context())
	if err != nil || len(languages) != 1 || len(*paths) != 3 {
		t.Errorf("got %v, %v after %d requests", languages, err, len(*paths))
	}
}

func TestTheContextEndsTheWaitForARetry(t *testing.T) {
	client, _ := serve(t, reply{status: 503, retryAfter: "30"})
	ctx, cancel := context.WithTimeout(t.Context(), 50*time.Millisecond)
	defer cancel()

	_, err := client.Languages(ctx)
	if !errors.Is(err, context.DeadlineExceeded) {
		t.Errorf("got %v", err)
	}
}

func TestLiveAPIMatchesTheModels(t *testing.T) {
	address := os.Getenv("BOOKINFO_LIVE")
	if address == "" {
		t.Skip("set BOOKINFO_LIVE to call a real API")
	}
	client := New()
	client.BaseURL = address

	book, err := client.ISBN(t.Context(), "978-0-7475-3269-9")
	if err != nil || !book.Cover {
		t.Fatalf("got %+v, %v", book, err)
	}
	work, err := client.Work(t.Context(), book.ID, nil)
	if err != nil || work.Authors[0].Name != "J. K. Rowling" || work.Series == nil {
		t.Fatalf("got %+v, %v", work, err)
	}
	series, err := client.Series(t.Context(), work.Series.ID, nil)
	if err != nil || series.Works[1].Position != 2 {
		t.Errorf("got %+v, %v", series, err)
	}
	author, err := client.Author(t.Context(), work.Authors[0].ID, nil)
	if err != nil || len(author.Records) == 0 || len(work.Records) == 0 {
		t.Errorf("got %+v, %v", author, err)
	}

	facts, err := client.Facts(t.Context(), KindAuthor, author.ID, "")
	if err != nil || len(facts.Records) == 0 {
		t.Fatalf("got %+v, %v", facts, err)
	}
	record := facts.Records[0]
	found, err := client.FindFacts(t.Context(), record.Site, KindAuthor, record.ID)
	if err != nil || len(found) == 0 {
		t.Errorf("got %+v, %v", found, err)
	}
	random, err := client.Random(t.Context(), &Options{Tag: "fantasy"})
	if err != nil || random.Title == "" {
		t.Errorf("got %+v, %v", random, err)
	}
	works, err := client.FindWorks(t.Context(), "ol:OL82563W", nil)
	if err != nil || len(works) != 1 || works[0].ID != 82563 {
		t.Errorf("got %+v, %v", works, err)
	}
	editions, err := client.Editions(t.Context(), work.ID, &Options{Limit: 2})
	if err != nil || len(editions) != 2 {
		t.Errorf("got %+v, %v", editions, err)
	}
	tag, err := client.Tag(t.Context(), "fantasy")
	if err != nil || len(tag.Languages) == 0 || tag.Languages[0].Works == 0 {
		t.Errorf("got %+v, %v", tag, err)
	}
	changes, err := client.Changes(t.Context(), time.Unix(0, 0), nil)
	if err != nil || changes.Catalogue == "" {
		t.Errorf("got %+v, %v", changes, err)
	}
	suspects, err := client.Suspects(t.Context(), &SuspectOptions{Limit: 1})
	if err != nil || len(suspects.Results) != 1 {
		t.Errorf("got %+v, %v", suspects, err)
	}
}

func TestDelaysStayWithinThirtySeconds(t *testing.T) {
	delays := map[string]time.Duration{"": 4, "3": 3, "-5": 0, "9223372037": 30}
	for header, seconds := range delays {
		failure := &Error{retryAfter: header}
		if delay := failure.delay(2); delay != seconds*time.Second {
			t.Errorf("got %s for %q", delay, header)
		}
	}
	if delay := (&Error{}).delay(100); delay != 30*time.Second {
		t.Errorf("got %s after 100 attempts", delay)
	}
}

func FuzzAnswers(f *testing.F) {
	f.Add(200, `{"results":[{"id":1,"title":"Dune"}]}`, "")
	f.Add(404, `{"error":{"code":"not_found","message":"No such book"}}`, "")
	f.Add(429, `{"error":[]}`, "-1")

	f.Fuzz(func(t *testing.T, status int, body, retryAfter string) {
		client := New()
		client.Retries = 0
		client.HTTP.Transport = roundTrip(func(*http.Request) (*http.Response, error) {
			return &http.Response{
				StatusCode: status,
				Header:     http.Header{"Retry-After": {retryAfter}},
				Body:       io.NopCloser(strings.NewReader(body)),
			}, nil
		})

		_, err := client.Search(t.Context(), "dune", nil)

		var failure *Error
		if err != nil && !errors.As(err, &failure) {
			t.Fatalf("got %T, want *Error", err)
		}
		if failure == nil {
			return
		}
		if delay := failure.delay(0); delay < 0 || delay > 30*time.Second {
			t.Errorf("waits %v", delay)
		}
	})
}

type roundTrip func(*http.Request) (*http.Response, error)

func (r roundTrip) RoundTrip(request *http.Request) (*http.Response, error) {
	return r(request)
}
