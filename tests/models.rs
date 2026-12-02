//! The model helpers and the factory, like the PHP package's.

mod common;

use laravel::testing::prelude::*;
use short_url::ShortUrl;

async fn link(key: &str, destination: &str) -> ShortUrl {
    ShortUrl::builder()
        .destination_url(destination)
        .url_key(key)
        .make()
        .await
        .unwrap()
}

#[laravel::test(app = common::create)]
async fn finds_a_short_url_by_its_key(_app: Application) {
    let link = link("promo", "https://example.com/a").await;

    assert_eq!(
        ShortUrl::find_by_key("promo").await.unwrap().map(|found| found.id),
        Some(link.id)
    );
    assert!(ShortUrl::find_by_key("missing").await.unwrap().is_none());
}

#[laravel::test(app = common::create)]
async fn finds_every_short_url_for_a_destination(_app: Application) {
    let first = link("first", "https://example.com/a").await;
    let second = link("second", "https://example.com/a").await;
    link("other", "https://example.com/b").await;

    let found: Vec<i64> = ShortUrl::find_by_destination_url("https://example.com/a")
        .await
        .unwrap()
        .iter()
        .map(|short_url| short_url.id)
        .collect();

    assert_eq!(found, vec![first.id, second.id]);
}

#[laravel::test(app = common::create)]
async fn lists_the_tracked_fields_in_the_php_order(_app: Application) {
    let link = ShortUrl::builder()
        .destination_url("https://example.com/a")
        .track_visits(false)
        .track_ip_address(false)
        .track_browser(false)
        .make()
        .await
        .unwrap();

    assert!(!link.tracking_enabled());
    assert_eq!(
        link.tracking_fields(),
        vec![
            "operating_system",
            "operating_system_version",
            "browser_version",
            "referer_url",
            "device_type"
        ]
    );
}

#[laravel::test(app = common::create)]
async fn a_visit_knows_its_short_url_and_a_short_url_its_visits(app: Application) {
    let link = link("promo", "https://example.com/a").await;

    app.get("/promo").await.assert_status(301);
    app.get("/promo").await.assert_status(301);

    let visits = link.visits().await.unwrap();
    assert_eq!(visits.len(), 2);
    assert!(visits[0].id < visits[1].id);
    assert_eq!(
        visits[0].short_url().await.unwrap().map(|found| found.id),
        Some(link.id)
    );
}

#[laravel::test(app = common::create)]
async fn the_factory_makes_working_short_urls(app: Application) {
    let link = ShortUrl::factory().create().await.unwrap();

    assert_eq!(link.url_key.chars().count(), 10);
    assert!([301, 302].contains(&link.redirect_status_code));
    assert!(link.activated_at.is_some() && link.deactivated_at.is_none());

    app.get(format!("/{}", link.url_key)).await.assert_redirect();
}

#[laravel::test(app = common::create)]
async fn a_deactivated_factory_short_url_is_not_found(app: Application) {
    let link = ShortUrl::factory().deactivated().create().await.unwrap();

    app.get(format!("/{}", link.url_key)).await.assert_not_found();
}

#[laravel::test(app = common::create)]
async fn an_inactive_factory_short_url_still_redirects_like_php(app: Application) {
    let link = ShortUrl::factory().inactive().create().await.unwrap();

    assert!(link.activated_at.is_none() && link.deactivated_at.is_none());
    app.get(format!("/{}", link.url_key)).await.assert_redirect();
}
