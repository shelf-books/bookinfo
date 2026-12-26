// Copyright the bookinfo contributors
// SPDX-License-Identifier: MIT

use crate::{Error, Result};
use serde::Deserialize;
use std::{thread::sleep, time::Duration};
use ureq::http::{Response, StatusCode};
use ureq::{Body, RequestBuilder, typestate::WithoutBody};

pub const USER_AGENT: &str = concat!("bookinfo-rust/", env!("CARGO_PKG_VERSION"));
const MAX_RETRY_SECONDS: u64 = 30;

#[derive(Deserialize)]
struct ErrorBody {
    error: ErrorDetails,
}

#[derive(Deserialize)]
struct ErrorDetails {
    code: String,
    message: String,
}

pub struct Failure {
    pub error: Error,
    temporary: bool,
    /// Seconds the server asked to wait.
    retry_after: Option<u64>,
}

pub type Attempt<T> = std::result::Result<T, Failure>;

impl From<Error> for Failure {
    fn from(error: Error) -> Failure {
        Failure {
            error,
            temporary: false,
            retry_after: None,
        }
    }
}

impl From<ureq::Error> for Failure {
    fn from(error: ureq::Error) -> Failure {
        use ureq::Error::{ConnectionFailed, HostNotFound, Io, Timeout};
        let temporary =
            matches!(error, Io(_) | Timeout(_) | HostNotFound | ConnectionFailed);
        Failure {
            error: Error::Network(error.into_io()),
            temporary,
            retry_after: None,
        }
    }
}

/// Sends a request and turns answers that report an error into one.
pub fn send(request: RequestBuilder<WithoutBody>) -> Attempt<Response<Body>> {
    let mut response = request.call()?;
    if response.status().is_success() {
        return Ok(response);
    }
    let body = response.body_mut().read_to_string()?;
    let header = response.headers().get("retry-after");
    Err(Failure {
        error: api_error(response.status(), &body),
        temporary: matches!(response.status().as_u16(), 429 | 502 | 503 | 504),
        retry_after: header.and_then(|value| value.to_str().ok()?.parse().ok()),
    })
}

/// Repeats an attempt that failed for a reason that may pass.
pub fn retry<T>(retries: u32, mut attempt: impl FnMut() -> Attempt<T>) -> Result<T> {
    let mut failures = 0;
    loop {
        let failure = match attempt() {
            Ok(value) => return Ok(value),
            Err(failure) => failure,
        };
        if failures >= retries || !failure.temporary {
            return Err(failure.error);
        }
        let delay = failure
            .retry_after
            .unwrap_or(2_u64.saturating_pow(failures));
        sleep(Duration::from_secs(delay.min(MAX_RETRY_SECONDS)));
        failures += 1;
    }
}

fn api_error(status: StatusCode, body: &str) -> Error {
    let details = serde_json::from_str(body).map(|body: ErrorBody| body.error);
    let details = details.unwrap_or_else(|_| ErrorDetails {
        code: "http_error".to_string(),
        message: status.to_string(),
    });
    Error::Api {
        status: status.as_u16(),
        code: details.code,
        message: details.message,
    }
}
