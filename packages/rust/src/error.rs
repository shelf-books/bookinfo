use std::{fmt, io};

/// Why a request failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The API answered with an error, like `not_found` or `invalid_parameter`.
    Api {
        status: u16,
        code: String,
        message: String,
    },
    /// The server could not be reached.
    Network(io::Error),
    /// The answer was not the expected JSON.
    Decode(serde_json::Error),
    /// The database could not be stored or is damaged.
    #[cfg(feature = "offline")]
    Storage(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Api { code, message, .. } => write!(formatter, "{code}: {message}"),
            Error::Network(_) => write!(formatter, "network error"),
            Error::Decode(_) => write!(formatter, "invalid response"),
            #[cfg(feature = "offline")]
            Error::Storage(error) => write!(formatter, "book database: {error}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Api { .. } => None,
            Error::Network(error) => Some(error),
            Error::Decode(error) => Some(error),
            #[cfg(feature = "offline")]
            Error::Storage(error) => Some(error),
        }
    }
}
