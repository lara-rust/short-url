use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use short_url::ShortUrlServiceProvider;

/// A minimal application with the package installed, on SQLite, with the package's tables.
///
/// The private network is a trusted proxy, like a load balancer, and the visitor's address is the
/// last `X-Forwarded-For` entry: the golden file was generated on an application behind an AWS
/// load balancer that keeps that rule.
pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("DB_CONNECTION", "sqlite"),
            ("DATABASE_URL", "sqlite://storage/testing.sqlite?mode=rwc"),
            ("CACHE_STORE", "memory"),
            ("QUEUE_CONNECTION", "sync"),
            ("SESSION_DRIVER", "memory"),
            ("SHORT_URL_CLIENT_IP_FROM_LAST_FORWARDED", "true"),
            ("SHORT_URL_REQUESTS_PER_MINUTE", "100000"),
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
