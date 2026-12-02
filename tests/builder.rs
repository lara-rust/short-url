//! The builder's contract with PHP: every case in `contract/builder-cases.json` builds a short URL
//! with this package and compares it with what the PHP package's `Builder` stored, or with the
//! message of the exception it threw (`contract/builder-golden.json`, measured on the PHP package as
//! `contract/README.md` describes).

mod common;

use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};

use serde_json::Value;
use short_url::{ShortUrl, ShortUrlConfig, ShortUrlError};

const CASES: &str = include_str!("../contract/builder-cases.json");
const GOLDEN: &str = include_str!("../contract/builder-golden.json");

#[laravel::test(app = common::create)]
async fn every_case_builds_like_php(app: Application) {
    let spec: Value = serde_json::from_str(CASES).unwrap();
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let now: Timestamp = spec["frozen_now"].as_str().unwrap().parse().unwrap();
    let cases = spec["cases"].as_array().unwrap();
    let expectations = golden["cases"].as_array().unwrap();
    let base = laravel::config().section::<ShortUrlConfig>().clone();

    assert_eq!(
        cases.len(),
        expectations.len(),
        "builder-cases.json and builder-golden.json differ"
    );

    let mut mismatches = Vec::new();

    for (case, expected) in cases.iter().zip(expectations) {
        let name = case["name"].as_str().unwrap();
        assert_eq!(name, expected["name"].as_str().unwrap());

        db::table("short_url_visits").delete().await.unwrap();
        db::table("short_urls").delete().await.unwrap();
        app.travel_to(now);

        for key in case["existing_keys"].as_array().unwrap() {
            let key = key.as_str().unwrap();
            create!(ShortUrl {
                destination_url: "https://example.com/existing",
                url_key: key,
                default_short_url: format!("https://short.example.test/{key}"),
                single_use: false,
                track_visits: false,
            })
            .await
            .unwrap();
        }

        let config = config_for(&base, &spec["base_config"], &case["config"]);
        let result = builder_for(&case["build"], now)
            .using_config(config.clone())
            .make()
            .await;

        match (result, expected["error"].as_str()) {
            (Err(error), Some(message)) => {
                let actual = error.downcast_ref::<ShortUrlError>().map(ToString::to_string);
                if actual.as_deref() != Some(message) {
                    mismatches.push(format!("{name}: error {actual:?}, PHP {message:?}"));
                }
            }
            (Err(error), None) => mismatches.push(format!("{name}: error {error}, PHP built it")),
            (Ok(_), Some(message)) => mismatches.push(format!("{name}: built it, PHP failed with {message:?}")),
            (Ok(short_url), None) => {
                let actual = short_url_json(&short_url, &case["build"], &config);
                if actual != expected["short_url"] {
                    mismatches.push(format!("{name}:\n  Rust {actual}\n  PHP  {}", expected["short_url"]));
                }
            }
        }
    }

    assert!(
        mismatches.is_empty(),
        "{} of {} cases differ from PHP:\n{}",
        mismatches.len(),
        cases.len(),
        mismatches.join("\n")
    );
}

/// The case's configuration: the test application's, with the base and the case's overrides.
fn config_for(base: &ShortUrlConfig, defaults: &Value, overrides: &Value) -> ShortUrlConfig {
    let mut config = base.clone();

    for settings in [defaults, overrides] {
        if let Some(prefix) = settings.get("prefix") {
            config.prefix = prefix.as_str().unwrap_or_default().to_owned();
        }
        if let Some(default_url) = settings.get("default_url") {
            config.default_url = default_url.as_str().map(str::to_owned);
        }
        if let Some(value) = settings["forward_query_params"].as_bool() {
            config.forward_query_params = value;
        }
        if let Some(value) = settings["enforce_https"].as_bool() {
            config.enforce_https = value;
        }
        if let Some(schemes) = settings["allowed_url_schemes"].as_array() {
            config.allowed_url_schemes = schemes
                .iter()
                .map(|scheme| scheme.as_str().unwrap().to_owned())
                .collect();
        }
        if let Some(length) = settings["key_length"].as_u64() {
            config.key_length = usize::try_from(length).unwrap();
        }
        if let Some(value) = settings["tracking"]["default_enabled"].as_bool() {
            config.track_visits = value;
        }

        let fields = &settings["tracking"]["fields"];
        let flags = [
            ("ip_address", &mut config.track_ip_address),
            ("operating_system", &mut config.track_operating_system),
            ("operating_system_version", &mut config.track_operating_system_version),
            ("browser", &mut config.track_browser),
            ("browser_version", &mut config.track_browser_version),
            ("referer_url", &mut config.track_referer_url),
            ("device_type", &mut config.track_device_type),
        ];
        for (field, flag) in flags {
            if let Some(value) = fields[field].as_bool() {
                *flag = value;
            }
        }
    }

    config
}

type Setter = fn(short_url::Builder, bool) -> short_url::Builder;

fn builder_for(build: &Value, now: Timestamp) -> short_url::Builder {
    let mut builder = ShortUrl::builder();

    if let Some(url) = build["destination_url"].as_str() {
        builder = builder.destination_url(url);
    }
    if let Some(key) = build["url_key"].as_str() {
        builder = builder.url_key(key);
    }

    let flags: [(&str, Setter); 11] = [
        ("single_use", short_url::Builder::single_use),
        ("secure", short_url::Builder::secure),
        ("forward_query_params", short_url::Builder::forward_query_params),
        ("track_visits", short_url::Builder::track_visits),
        ("track_ip_address", short_url::Builder::track_ip_address),
        ("track_operating_system", short_url::Builder::track_operating_system),
        (
            "track_operating_system_version",
            short_url::Builder::track_operating_system_version,
        ),
        ("track_browser", short_url::Builder::track_browser),
        ("track_browser_version", short_url::Builder::track_browser_version),
        ("track_referer_url", short_url::Builder::track_referer_url),
        ("track_device_type", short_url::Builder::track_device_type),
    ];
    for (field, set) in flags {
        if let Some(value) = build[field].as_bool() {
            builder = set(builder, value);
        }
    }

    if let Some(status) = build["redirect_status_code"].as_u64() {
        builder = builder.redirect_status_code(u16::try_from(status).unwrap());
    }
    if let Some(seconds) = build["activate_offset_seconds"].as_i64() {
        builder = builder.activate_at(now + seconds.seconds());
    }
    if let Some(seconds) = build["deactivate_offset_seconds"].as_i64() {
        builder = builder.deactivate_at(now + seconds.seconds());
    }

    builder
}

/// The stored short URL in the golden file's shape: a generated key is checked against the
/// alphabet here and written as `{key}` in `default_short_url`, since it's random.
fn short_url_json(short_url: &ShortUrl, build: &Value, config: &ShortUrlConfig) -> Value {
    let generated = build["url_key"].as_str().is_none_or(str::is_empty);
    let key = &short_url.url_key;

    if generated {
        assert!(
            key.chars().all(|character| config.alphabet.contains(character)),
            "generated key {key} has characters outside the alphabet"
        );
    }

    let iso = |at: Option<Timestamp>| at.map(|at| at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string());

    serde_json::json!({
        "destination_url": short_url.destination_url,
        "url_key": if generated { None } else { Some(key.clone()) },
        "url_key_length": key.chars().count(),
        "default_short_url": if generated {
            short_url.default_short_url.replace(key.as_str(), "{key}")
        } else {
            short_url.default_short_url.clone()
        },
        "single_use": short_url.single_use,
        "forward_query_params": short_url.forward_query_params,
        "track_visits": short_url.track_visits,
        "redirect_status_code": short_url.redirect_status_code,
        "track_ip_address": short_url.track_ip_address,
        "track_operating_system": short_url.track_operating_system,
        "track_operating_system_version": short_url.track_operating_system_version,
        "track_browser": short_url.track_browser,
        "track_browser_version": short_url.track_browser_version,
        "track_referer_url": short_url.track_referer_url,
        "track_device_type": short_url.track_device_type,
        "activated_at": iso(short_url.activated_at),
        "deactivated_at": iso(short_url.deactivated_at),
    })
}
