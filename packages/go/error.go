// Copyright the bookinfo contributors
// SPDX-License-Identifier: MIT

package bookinfo

import (
	"fmt"
	"strconv"
	"time"
)

// Error is returned for every failed request, unless the context ended it or the
// BaseURL is invalid.
type Error struct {
	Status  int    // HTTP status, 0 when the server could not be reached
	Code    string // like "not_found", "invalid_parameter" or "rate_limited"
	Message string

	retryAfter string
	cause      error
}

func (e *Error) Error() string {
	return fmt.Sprintf("bookinfo: %s: %s", e.Code, e.Message)
}

func (e *Error) Unwrap() error { return e.cause }

func (e *Error) temporary() bool {
	switch e.Status {
	case 0, 429, 502, 503, 504:
		return true
	}
	return false
}

// delay is the time the server asked to wait, or a growing one, up to 30 seconds.
func (e *Error) delay(attempt int) time.Duration {
	seconds, err := strconv.Atoi(e.retryAfter)
	if err != nil {
		seconds = 1 << min(attempt, 5)
	}
	return time.Duration(min(max(seconds, 0), 30)) * time.Second
}
