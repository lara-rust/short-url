//! The contract with PHP: every case in `contract/cases.json` runs against this package and is
//! compared with what the PHP package's controller answered (`contract/golden.json`, measured on
//! the PHP package as `contract/README.md` describes): the status, the `Location` header and the
//! visit.

mod common;

use std::net::IpAddr;

use laravel::db;
use laravel::http::Method;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::Value;
use short_url::{ShortUrl, ShortUrlVisit};

const CASES: &str = include_str!("../contract/cases.json");
const GOLDEN: &str = include_str!("../contract/golden.json");

#[laravel::test(app = common::create)]
async fn every_case_answers_like_php(app: Application) {
    let spec: Value = serde_json::from_str(CASES).unwrap();
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let now: Timestamp = spec["frozen_now"].as_str().unwrap().parse().unwrap();

    let mut mismatches = Vec::new();
    let cases = spec["cases"].as_array().unwrap();
    let expectations = golden["cases"].as_array().unwrap();

    assert_eq!(
        cases.len(),
        expectations.len(),
        "cases.json and golden.json have different cases"
    );

    for (case, expected) in cases.iter().zip(expectations) {
        let name = case["name"].as_str().unwrap();
        assert_eq!(name, expected["name"].as_str().unwrap());

        db::table("short_url_visits").delete().await.unwrap();
        db::table("short_urls").delete().await.unwrap();
        app.travel_to(now);

        for link in case["links"].as_array().unwrap() {
            insert_link(link, now).await;
        }

        let request = &case["request"];
        let ip: IpAddr = request["ip"]
            .as_str()
            .or(spec["default_ip"].as_str())
            .unwrap()
            .parse()
            .unwrap();

        let method: Method = request["method"].as_str().unwrap_or("GET").parse().unwrap();
        let mut pending = app
            .request(method, request["path"].as_str().unwrap())
            .with_ip(ip)
            .header("user-agent", spec["default_user_agent"].as_str().unwrap());

        if let Some(headers) = request["headers"].as_object() {
            for (header, value) in headers {
                pending = pending.header(header, value.as_str().unwrap());
            }
        }

        let visits_before = db::table("short_url_visits").count().await.unwrap();
        let response = pending.await;
        let visits_after = db::table("short_url_visits").count().await.unwrap();

        let actual_status = u64::from(response.status().as_u16());
        if Some(actual_status) != expected["status"].as_u64() {
            mismatches.push(format!("{name}: status {actual_status}, PHP {}", expected["status"]));
        }

        let actual_location = response.header("location").map(str::to_owned);
        let expected_location = expected["location"].as_str().map(str::to_owned);
        if actual_location != expected_location {
            mismatches.push(format!(
                "{name}: Location {actual_location:?}, PHP {expected_location:?}"
            ));
        }

        let recorded = visits_after - visits_before;
        if Some(recorded) != expected["visits_recorded"].as_u64() {
            mismatches.push(format!(
                "{name}: {recorded} visits, PHP {}",
                expected["visits_recorded"]
            ));
        }

        let visit = ShortUrlVisit::query()
            .order_by(ShortUrlVisit::id.desc())
            .first()
            .await
            .unwrap();
        let actual_visit = visit.filter(|_| recorded > 0).map(|visit| visit_json(&visit));

        if actual_visit.as_ref() != expected["visit"].as_object().map(|_| &expected["visit"]) {
            mismatches.push(format!(
                "{name}: visit {}, PHP {}",
                actual_visit.map_or("null".to_owned(), |visit| visit.to_string()),
                expected["visit"]
            ));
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

async fn insert_link(link: &Value, now: Timestamp) {
    let tracks = |field: &str| match link.get("track") {
        Some(track) => track[field].as_bool().unwrap_or(false),
        None => true,
    };
    let offset = |field: &str| link[field].as_i64().map(|seconds| now + seconds.seconds());

    let short_url = create!(ShortUrl {
        destination_url: link["destination_url"].as_str().unwrap(),
        url_key: link["url_key"].as_str().unwrap(),
        default_short_url: format!("https://short.example.test/{}", link["url_key"].as_str().unwrap()),
        single_use: link["single_use"].as_bool().unwrap_or(false),
        forward_query_params: link["forward_query_params"].as_bool().unwrap_or(true),
        track_visits: link["track_visits"].as_bool().unwrap_or(true),
        redirect_status_code: link["redirect_status_code"].as_i64().unwrap_or(301) as i32,
        track_ip_address: tracks("ip_address"),
        track_operating_system: tracks("operating_system"),
        track_operating_system_version: tracks("operating_system_version"),
        track_browser: tracks("browser"),
        track_browser_version: tracks("browser_version"),
        track_referer_url: tracks("referer_url"),
        track_device_type: tracks("device_type"),
        activated_at: offset("activated_offset_seconds").unwrap_or(now - 86_400.seconds()),
        deactivated_at: offset("deactivated_offset_seconds"),
    })
    .await
    .unwrap();

    for _ in 0..link["prior_visits"].as_u64().unwrap_or(0) {
        create!(ShortUrlVisit {
            short_url_id: short_url.id,
            visited_at: now - 60.seconds(),
        })
        .await
        .unwrap();
    }
}

fn visit_json(visit: &ShortUrlVisit) -> Value {
    serde_json::json!({
        "ip_address": visit.ip_address,
        "operating_system": visit.operating_system,
        "operating_system_version": visit.operating_system_version,
        "browser": visit.browser,
        "browser_version": visit.browser_version,
        "referer_url": visit.referer_url,
        "device_type": visit.device_type,
        "visited_at": visit.visited_at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string(),
    })
}
