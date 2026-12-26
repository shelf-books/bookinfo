// Copyright the bookinfo contributors
// SPDX-License-Identifier: MIT

package bookinfo

import (
	"net/url"
	"strconv"
)

type Sort string

const (
	SortPopular Sort = "popular"
	SortYear    Sort = "year"
	SortNewest  Sort = "newest"
	SortTitle   Sort = "title"
	SortRating  Sort = "rating"
	SortRandom  Sort = "random" // only for [Client.Search]
)

type CoverFilter string

const (
	WithCover    CoverFilter = "true"
	WithoutCover CoverFilter = "false"
)

// Options narrow a request. Zero fields are left out, and each method lists the
// ones it uses. Nil is the same as an empty Options.
type Options struct {
	Language string // catalogue code like "en" or "de"
	Author   int    // author id
	Tag      string // slug from [Client.Tags], or several like "ghosts,-romance"
	YearFrom int
	YearTo   int
	Cover    CoverFilter
	Sort     Sort
	Limit    int
	Page     int
	Cursor   int // how many books to skip, instead of Page
}

func (options *Options) query() url.Values {
	query := url.Values{}
	if options == nil {
		return query
	}

	texts := map[string]string{
		"language": options.Language,
		"tag":      options.Tag,
		"cover":    string(options.Cover),
		"sort":     string(options.Sort),
	}
	for name, text := range texts {
		if text != "" {
			query.Set(name, text)
		}
	}

	numbers := map[string]int{
		"author":    options.Author,
		"year_from": options.YearFrom,
		"year_to":   options.YearTo,
		"limit":     options.Limit,
		"page":      options.Page,
		"cursor":    options.Cursor,
	}
	for name, number := range numbers {
		if number != 0 {
			query.Set(name, strconv.Itoa(number))
		}
	}
	return query
}

// SuspectOptions narrow [Client.Suspects]. Nil is the same as an empty
// SuspectOptions.
type SuspectOptions struct {
	Check  string // like "birth_dates"
	Kind   Kind   // KindWork or KindAuthor
	Cursor string // Next of the previous answer
	Limit  int
}

func (options *SuspectOptions) query() url.Values {
	query := url.Values{}
	if options == nil {
		return query
	}

	texts := map[string]string{
		"check":  options.Check,
		"kind":   string(options.Kind),
		"cursor": options.Cursor,
	}
	for name, text := range texts {
		if text != "" {
			query.Set(name, text)
		}
	}
	if options.Limit != 0 {
		query.Set("limit", strconv.Itoa(options.Limit))
	}
	return query
}
