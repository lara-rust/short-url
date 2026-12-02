//! Where the short URL route lives: `/short/{key}` by default, like the PHP package, `/{key}`
//! without a prefix, nowhere when the application registers it itself, and in the `web` group when
//! the application puts it there.

mod common;

use laravel::db;
use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use short_url::{ShortUrl, ShortUrlConfig};

async fn link(key: &str) {
    ShortUrl::builder()
        .destination_url("https://example.com/landing")
        .url_key(key)
        .make()
        .await
        .unwrap();
}

fn with_prefix(prefix: &str) -> ApplicationBuilder {
    common::configure().with_env("SHORT_URL_PREFIX", prefix)
}

fn default_prefix() -> Application {
    with_prefix("short").create()
}

fn custom_prefix() -> Application {
    with_prefix("/go/").create()
}

fn no_prefix() -> Application {
    with_prefix("/").create()
}

fn registered_by_the_application() -> Application {
    with_prefix("short")
        .with_env("SHORT_URL_DISABLE_DEFAULT_ROUTE", "true")
        .with_routing(|routing, config| {
            let short_urls = config.section::<ShortUrlConfig>().clone();
            routing.routes(move |route| {
                route
                    .prefix("/links")
                    .group(|route| short_url::routes(route, &short_urls));
            });
        })
        .create()
}

fn in_the_web_group() -> Application {
    common::in_the_web_group().create()
}

fn disabled() -> Application {
    with_prefix("short")
        .with_env("SHORT_URL_DISABLE_DEFAULT_ROUTE", "true")
        .create()
}

#[laravel::test(app = default_prefix)]
async fn the_default_route_has_the_short_prefix(app: Application) {
    link("promo").await;

    app.get("/short/promo")
        .await
        .assert_redirect_to("https://example.com/landing");
    app.get("/promo").await.assert_not_found();
}

#[laravel::test(app = custom_prefix)]
async fn the_prefix_is_configurable_and_trimmed(app: Application) {
    link("promo").await;

    app.get("/go/promo")
        .await
        .assert_redirect_to("https://example.com/landing");
    app.get("/short/promo").await.assert_not_found();
}

#[laravel::test(app = no_prefix)]
async fn an_empty_prefix_serves_the_key_at_the_root(app: Application) {
    link("promo").await;

    app.get("/promo")
        .await
        .assert_redirect_to("https://example.com/landing");
}

#[laravel::test(app = disabled)]
async fn the_default_route_can_be_disabled(app: Application) {
    link("promo").await;

    app.get("/short/promo").await.assert_not_found();
}

#[laravel::test(app = registered_by_the_application)]
async fn the_application_can_register_the_route_in_its_own_group(app: Application) {
    link("promo").await;

    app.get("/links/short/promo")
        .await
        .assert_redirect_to("https://example.com/landing");
    app.get("/short/promo").await.assert_not_found();
}

#[laravel::test(app = no_prefix)]
async fn a_head_request_redirects_without_a_body(app: Application) {
    link("promo").await;

    let response = app.request(laravel::http::Method::HEAD, "/promo").await;
    response
        .assert_status(301)
        .assert_header("location", "https://example.com/landing");
    assert!(response.text().is_empty());
}

#[laravel::test(app = in_the_web_group)]
async fn the_route_can_run_in_the_web_group_with_a_session(app: Application) {
    link("promo").await;

    let first = app.get("/promo").await;
    first
        .assert_status(301)
        .assert_redirect_to("https://example.com/landing");
    assert!(first.cookie("XSRF-TOKEN").is_some());
    assert_eq!(db::table("sessions").count().await.unwrap(), 1);

    // A visitor who comes back keeps the session; a new one opens another.
    app.get("/promo").with_cookies_from(&first).await.assert_status(301);
    assert_eq!(db::table("sessions").count().await.unwrap(), 1);

    app.get("/promo").await.assert_status(301);
    assert_eq!(db::table("sessions").count().await.unwrap(), 2);
    assert_eq!(db::table("short_url_visits").count().await.unwrap(), 3);
}
