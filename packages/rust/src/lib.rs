// Copyright the bookinfo contributors
// SPDX-License-Identifier: MIT

#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

mod client;
mod error;
mod http;
mod models;
mod options;

pub use client::Client;
pub use error::Error;
pub use models::*;
pub use options::{Options, Sort, SuspectOptions};

pub type Result<T> = std::result::Result<T, Error>;
