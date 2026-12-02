//! What a visit does beyond the contract: the event, the IP address rule and a broken status.

mod common;

use laravel::db::{self, col, values};
use laravel::event;
use laravel::testing::prelude::*;
use short_url::{ShortUrl, ShortUrlVisit, ShortUrlVisited};

async fn link(key: &str) -> ShortUrl {
    ShortUrl::builder()
        .destination_url("https://example.com/a")
        .url_key(key)
        .make()
        .await
        .unwrap()
}

#[laravel::test(app = common::create)]
async fn a_visit_dispatches_the_event_with_the_ids(app: Application) {
    let events = event::fake();
    let link = link("promo").await;

    app.get("/promo").await.assert_status(301);

    let visit = ShortUrlVisit::query().first().await.unwrap().unwrap();
    events.assert_dispatched_times::<ShortUrlVisited>(1);
    events.assert_dispatched_where::<ShortUrlVisited>(|event| {
        event.short_url_id == link.id && event.visit_id == visit.id
    });
}

#[laravel::test(app = common::create)]
async fn a_missing_link_dispatches_nothing_and_stores_nothing(app: Application) {
    let events = event::fake();

    app.get("/missing").await.assert_not_found();

    events.assert_dispatched_times::<ShortUrlVisited>(0);
    app.assert_database_empty("short_url_visits").await;
}

#[laravel::test(app = common::create)]
async fn a_status_that_is_not_a_redirect_is_a_server_error(app: Application) {
    let link = link("broken").await;
    db::table("short_urls")
        .filter(col("id").eq(link.id))
        .update(values! { redirect_status_code: 200 })
        .await
        .unwrap();

    app.get("/broken").await.assert_status(500);
}

fn laravel_rule() -> Application {
    common::configure()
        .with_env("SHORT_URL_CLIENT_IP_FROM_LAST_FORWARDED", "false")
        .create()
}

#[laravel::test(app = laravel_rule)]
async fn by_default_the_address_is_laravels_trusted_proxy_rule(app: Application) {
    link("promo").await;

    app.get("/promo")
        .with_ip([10, 0, 0, 1])
        .header("x-forwarded-for", "198.51.100.7, not-an-address")
        .await
        .assert_status(301);

    app.assert_database_has("short_url_visits", json!({ "ip_address": "198.51.100.7" }))
        .await;
}

#[laravel::test(app = common::create)]
async fn the_last_forwarded_rule_falls_back_to_the_connection(app: Application) {
    link("promo").await;

    app.get("/promo")
        .with_ip([10, 0, 0, 1])
        .header("x-forwarded-for", "198.51.100.7, not-an-address")
        .await
        .assert_status(301);

    app.assert_database_has("short_url_visits", json!({ "ip_address": "10.0.0.1" }))
        .await;
}

#[laravel::test(app = common::create)]
async fn an_untrusted_peer_cannot_forge_its_address(app: Application) {
    link("promo").await;

    app.get("/promo")
        .with_ip([198, 51, 100, 9])
        .header("x-forwarded-for", "203.0.113.1")
        .await
        .assert_status(301);

    app.assert_database_has("short_url_visits", json!({ "ip_address": "198.51.100.9" }))
        .await;
}
