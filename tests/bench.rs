//! How long the package takes to answer a visit, measured in process with Laravel's test client:
//! no network, no TLS and no load balancer, so it compares the frameworks' work for one visit, not
//! a server under load. It only runs when `SHORT_URL_BENCH` is set, in release mode:
//!
//! ```shell
//! SHORT_URL_BENCH=1 cargo test --release --test bench -- --nocapture --test-threads 1
//! ```

mod common;

use std::time::{Duration, Instant};

use laravel::testing::prelude::*;
use short_url::{ShortUrl, php_query, user_agent};

const USER_AGENT: &str =
    "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/158.0.0.0 Mobile Safari/537.36";

fn enabled() -> bool {
    std::env::var("SHORT_URL_BENCH").is_ok()
}

fn report(label: &str, mut times: Vec<Duration>) {
    times.sort_unstable();
    let total: Duration = times.iter().sum();
    let count = times.len();
    let at = |share: f64| times[((count as f64 * share) as usize).min(count - 1)];

    println!(
        "{label}: {count} runs, mean {:.1} µs, p50 {:.1} µs, p95 {:.1} µs, p99 {:.1} µs, {:.0} per second",
        total.as_secs_f64() * 1e6 / count as f64,
        at(0.50).as_secs_f64() * 1e6,
        at(0.95).as_secs_f64() * 1e6,
        at(0.99).as_secs_f64() * 1e6,
        count as f64 / total.as_secs_f64(),
    );
}

/// A tracked visit that forwards its query: find the key, check the rules, parse the user agent,
/// store the visit, dispatch the event and redirect.
#[laravel::test(app = common::create)]
async fn a_visit(app: Application) {
    if !enabled() {
        return;
    }

    ShortUrl::builder()
        .destination_url("https://example.com/landing")
        .url_key("bench")
        .forward_query_params(true)
        .make()
        .await
        .unwrap();

    for _ in 0..500 {
        app.get("/bench?utm_source=wa&ref=42")
            .header("user-agent", USER_AGENT)
            .await
            .assert_status(301);
    }

    let mut times = Vec::with_capacity(10_000);
    for _ in 0..10_000 {
        let start = Instant::now();
        let response = app
            .get("/bench?utm_source=wa&ref=42")
            .header("user-agent", USER_AGENT)
            .await;
        times.push(start.elapsed());
        response.assert_status(301);
    }

    report("visit", times);
}

#[test]
fn parsing_a_user_agent() {
    if !enabled() {
        return;
    }

    let times = (0..100_000)
        .map(|_| {
            let start = Instant::now();
            std::hint::black_box(user_agent::parse(Some(std::hint::black_box(USER_AGENT))));
            start.elapsed()
        })
        .collect();

    report("user agent", times);
}

#[test]
fn forwarding_a_query() {
    if !enabled() {
        return;
    }

    let times = (0..100_000)
        .map(|_| {
            let start = Instant::now();
            std::hint::black_box(php_query::forward(
                std::hint::black_box("https://example.com/landing?ref=1"),
                Some(std::hint::black_box("utm_source=wa&ids[]=1&ids[]=2&q=hola%20mundo")),
            ));
            start.elapsed()
        })
        .collect();

    report("query", times);
}
