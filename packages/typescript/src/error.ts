// Copyright the bookinfo contributors
// SPDX-License-Identifier: MIT

export type ErrorCode =
  | 'not_found'
  | 'invalid_parameter'
  | 'rate_limited'
  | 'unavailable'
  | 'http_error'
  | 'invalid_response'
  | 'network_error'
  | (string & {});

export class BookInfoError extends Error {
  override readonly name = 'BookInfoError';
  /** HTTP status, 0 when the server could not be reached. */
  readonly status: number;
  readonly code: ErrorCode;
  /** Seconds the server asked to wait. */
  readonly retryAfter: number | undefined;

  constructor(
    status: number,
    code: ErrorCode,
    message: string,
    options: ErrorOptions & { retryAfter?: number | undefined } = {},
  ) {
    super(message, options);
    this.status = status;
    this.code = code;
    this.retryAfter = options.retryAfter;
  }
}
