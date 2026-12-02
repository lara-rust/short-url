#![allow(dead_code)]

use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use short_url::ShortUrlServiceProvider;

/// A minimal application with the package installed and the package's tables.
///
/// It runs on SQLite, or on the database in `TEST_DATABASE_URL`, such as the PostgreSQL that CI
/// starts. The private network is a trusted proxy, like a load balancer, and the visitor's address
/// is the last `X-Forwarded-For` entry: the golden file was generated on an application behind an
/// AWS load balancer that keeps that rule. The route has no prefix (`/{key}`), like that application.
pub fn configure() -> ApplicationBuilder {
    let database_url =
        std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| "sqlite://storage/testing.sqlite?mode=rwc".to_owned());
    let connection = if database_url.starts_with("postgres") {
        "postgres"
    } else {
        "sqlite"
    };

    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("DB_CONNECTION", connection),
            ("DATABASE_URL", database_url.as_str()),
            ("DB_TIME_PRECISION", "0"),
            ("APP_URL", "https://app.example.test"),
            ("CACHE_STORE", "memory"),
            ("QUEUE_CONNECTION", "sync"),
            ("SESSION_DRIVER", "memory"),
            ("SHORT_URL_CLIENT_IP_FROM_LAST_FORWARDED", "true"),
            ("SHORT_URL_PREFIX", "/"),
        ])
        .with_providers(|providers| {
            providers.add(ShortUrlServiceProvider);
        })
        .with_middleware(|middleware, _| {
            middleware.trust_proxies(["10.0.0.0/8"]);
        })
        .refresh_database()
}

pub fn create() -> Application {
    configure().create()
}
