#![doc = include_str!("../README.md")]
#![cfg_attr(not(feature = "offline"), forbid(unsafe_code))]
#![deny(unsafe_code)]

mod client;
mod error;
mod http;
mod models;
#[cfg(feature = "offline")]
pub mod offline;
mod options;

pub use client::Client;
pub use error::Error;
pub use models::*;
pub use options::{Options, Sort};

pub type Result<T> = std::result::Result<T, Error>;
