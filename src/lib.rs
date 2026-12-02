//! Short URLs for [Laravel Rust](https://laravel.com/rust).
//!
//! It does what [`ashallendesign/short-url`](https://github.com/ash-jc-allen/short-url) does in a
//! Laravel PHP application, on the same tables: it creates short URLs with the same rules, finds the
//! key, applies the access rules, stores the visit and redirects, forwarding the query string.
//! `tests/contract.rs` and `tests/builder.rs` check it against what the PHP package answered for
//! the same requests, so a PHP application and a Rust service can share one database.
//!
//! Register the provider in `src/app.rs`:
//!
//! ```ignore
//! Application::configure().with_providers(|providers| {
//!     providers.add(short_url::ShortUrlServiceProvider);
//! })
//! ```

#[cfg(feature = "create")]
pub mod builder;
pub mod client_ip;
pub mod config;
mod error;
pub mod events;
pub mod handler;
#[cfg(feature = "create")]
pub mod keys;
pub mod models;
pub mod php_query;
mod provider;
pub mod resolver;
mod routes;
pub mod user_agent;

#[cfg(feature = "create")]
pub use builder::Builder;
pub use config::ShortUrlConfig;
pub use error::ShortUrlError;
pub use events::ShortUrlVisited;
pub use models::{ShortUrl, ShortUrlFactory, ShortUrlVisit};
pub use provider::ShortUrlServiceProvider;
pub use routes::routes;
