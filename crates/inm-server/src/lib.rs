#![forbid(unsafe_code)]
pub mod config;
pub mod infrastructure;
pub mod network;
mod security;
pub mod transport;
pub mod wire;
type Result<T> = std::result::Result<T, &'static str>;
