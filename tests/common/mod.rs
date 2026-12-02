#![allow(dead_code)]

use laravel::container::Registrar;
use laravel::foundation::{ApplicationBuilder, ServiceProvider};
use laravel::testing::prelude::*;
use short_url::{ShortUrlConfig, ShortUrlServiceProvider};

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

/// The sessions table of the `database` driver.
struct SessionTable;

impl ServiceProvider for SessionTable {
    fn register(&self, app: &mut Registrar) {
        app.migrations().add(laravel::db::migrations!("tests/migrations"));
    }
}

/// The same application with the route in the `web` group, like a route in a Laravel PHP
/// application's `routes/web.php`: every visit starts a session, stored with the `database` driver,
/// and gets the session and `XSRF-TOKEN` cookies.
pub fn in_the_web_group() -> ApplicationBuilder {
    configure()
        .with_envs([
            ("SESSION_DRIVER", "database"),
            ("SHORT_URL_DISABLE_DEFAULT_ROUTE", "true"),
            // A key for the tests only, to encrypt the cookies.
            ("APP_KEY", "base64:dGVzdHMtb25seS1rZXktZm9yLXNob3J0LXVybC10ZXM="),
        ])
        .with_providers(|providers| {
            providers.add(SessionTable);
        })
        .with_routing(|routing, config| {
            let short_urls = config.section::<ShortUrlConfig>().clone();
            routing.web(move |route| short_url::routes(route, &short_urls));
        })
}
