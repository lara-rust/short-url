//! Short URLs for [Laravel Rust](https://laravel.com/rust).
//!
//! It does what [`ashallendesign/short-url`](https://github.com/ash-jc-allen/short-url) does in a
//! Laravel PHP application, on the same tables: it finds the key, applies the access rules, stores
//! the visit and redirects, forwarding the query string. `tests/contract.rs` checks it against what
//! the PHP package answered for the same requests, so a PHP application and a Rust service can share
//! one database.
//!
//! Register the provider in `src/app.rs`:
//!
//! ```ignore
//! Application::configure().with_providers(|providers| {
//!     providers.add(short_url::ShortUrlServiceProvider);
//! })
//! ```

pub mod client_ip;
pub mod config;
pub mod events;
pub mod handler;
#[cfg(feature = "create")]
pub mod keys;
pub mod models;
pub mod php_query;
mod provider;
pub mod resolver;
pub mod user_agent;

pub use config::ShortUrlConfig;
pub use events::ShortUrlVisited;
pub use models::{ShortUrl, ShortUrlVisit};
pub use provider::ShortUrlServiceProvider;
