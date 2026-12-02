//! The configuration: its defaults, the PHP package's, and the checks that stop a bad value at boot.

mod common;

use laravel::testing::prelude::*;
use short_url::{ShortUrl, ShortUrlConfig};

#[laravel::test(app = common::create)]
async fn the_defaults_are_the_php_packages(_app: Application) {
    let config = common::configure().with_envs([("SHORT_URL_PREFIX", "short")]).create();
    let config = config.config().section::<ShortUrlConfig>().clone();

    assert_eq!(config.route_prefix(), Some("short"));
    assert!(!config.disable_default_route);
    assert!(!config.forward_query_params);
    assert!(config.enforce_https);
    assert_eq!(config.url_schemes(), vec!["http://", "https://"]);
    assert_eq!(config.key_length, 5);
    assert_eq!(config.alphabet, short_url::config::DEFAULT_ALPHABET);
    assert!(config.track_visits && config.track_ip_address && config.track_device_type);
    assert_eq!(config.requests_per_minute, 0);
}

#[laravel::test]
async fn a_list_of_schemes_reads_from_the_environment() {
    let app = common::configure()
        .with_env("SHORT_URL_ALLOWED_URL_SCHEMES", "https://, mailto:")
        .create();

    assert_eq!(
        app.config().section::<ShortUrlConfig>().url_schemes(),
        vec!["https://", "mailto:"]
    );
}

async fn boot_error(name: &str, value: &str) -> String {
    common::configure()
        .with_env(name, value)
        .create()
        .boot()
        .await
        .expect_err("booting should fail")
        .to_string()
}

#[laravel::test]
async fn a_key_shorter_than_three_characters_stops_the_boot() {
    assert!(boot_error("SHORT_URL_KEY_LENGTH", "2").await.contains("at least 3"));
}

#[laravel::test]
async fn an_alphabet_with_one_character_stops_the_boot() {
    assert!(
        boot_error("SHORT_URL_ALPHABET", "aaaa")
            .await
            .contains("2 different characters")
    );
}

#[laravel::test]
async fn an_alphabet_a_url_would_change_stops_the_boot() {
    assert!(
        boot_error("SHORT_URL_ALPHABET", "ab/c")
            .await
            .contains("letters, digits")
    );
}

#[laravel::test]
async fn a_default_url_without_a_scheme_stops_the_boot() {
    assert!(
        boot_error("SHORT_URL_DEFAULT_URL", "short.example.test")
            .await
            .contains("http:// or https://")
    );
}

#[laravel::test(app = common::create)]
async fn a_custom_key_generator_is_retried_while_its_key_is_taken(_app: Application) {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Sequence(Arc<AtomicUsize>);

    impl short_url::keys::KeyGenerator for Sequence {
        fn generate(&self, _config: &ShortUrlConfig) -> laravel::Result<String> {
            Ok(format!("key-{}", self.0.fetch_add(1, Ordering::SeqCst).min(1)))
        }
    }

    let calls = Arc::new(AtomicUsize::new(0));
    ShortUrl::builder()
        .destination_url("https://example.com")
        .url_key("key-0")
        .make()
        .await
        .unwrap();

    let link = ShortUrl::builder()
        .destination_url("https://example.com")
        .key_generator(Sequence(calls.clone()))
        .make()
        .await
        .unwrap();

    assert_eq!(link.url_key, "key-1");
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[laravel::test(app = common::create)]
async fn generated_keys_are_unique(_app: Application) {
    let mut keys = std::collections::BTreeSet::new();
    for _ in 0..50 {
        let link = ShortUrl::builder()
            .destination_url("https://example.com")
            .make()
            .await
            .unwrap();
        keys.insert(link.url_key);
    }

    assert_eq!(keys.len(), 50);
}
