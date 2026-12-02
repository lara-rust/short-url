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

const WARM_UP: usize = 500;
const VISITS: usize = 10_000;

/// A tracked visit that forwards its query: find the key, check the rules, parse the user agent,
/// store the visit, dispatch the event and redirect.
async fn measure_visits(app: &Application, label: &str) {
    ShortUrl::builder()
        .destination_url("https://example.com/landing")
        .url_key("bench")
        .forward_query_params(true)
        .make()
        .await
        .unwrap();

    for _ in 0..WARM_UP {
        app.get("/bench?utm_source=wa&ref=42")
            .header("user-agent", USER_AGENT)
            .await
            .assert_status(301);
    }

    let mut times = Vec::with_capacity(VISITS);
    for _ in 0..VISITS {
        let start = Instant::now();
        let response = app
            .get("/bench?utm_source=wa&ref=42")
            .header("user-agent", USER_AGENT)
            .await;
        times.push(start.elapsed());
        response.assert_status(301);
    }

    report(label, times);
}

#[laravel::test(app = common::create)]
async fn a_visit(app: Application) {
    if !enabled() {
        return;
    }

    measure_visits(&app, "visit").await;
}

fn in_the_web_group() -> Application {
    common::in_the_web_group().create()
}

/// The same visit with the route in the `web` group: each new visitor also reads and stores a
/// session with the `database` driver and gets the session and `XSRF-TOKEN` cookies.
#[laravel::test(app = in_the_web_group)]
async fn a_visit_in_the_web_group(app: Application) {
    if !enabled() {
        return;
    }

    measure_visits(&app, "visit in the web group").await;

    let sessions = laravel::db::table("sessions").count().await.unwrap();
    assert_eq!(sessions, (WARM_UP + VISITS) as u64, "every visit stores a session");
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
