mod common;

use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use short_url::ShortUrl;

async fn link() {
    create!(ShortUrl {
        destination_url: "https://example.com/p",
        url_key: "throttled1",
        default_short_url: "https://short.example.test/throttled1",
        single_use: false,
        track_visits: false,
        activated_at: laravel::now().timestamp() - 1.minute(),
    })
    .await
    .unwrap();
}

#[laravel::test(app = common::create)]
async fn there_is_no_limit_by_default(app: Application) {
    link().await;

    for _ in 0..5 {
        app.get("/throttled1").await.assert_status(301);
    }
}

fn limited() -> Application {
    common::configure()
        .with_env("SHORT_URL_REQUESTS_PER_MINUTE", "2")
        .create()
}

#[laravel::test(app = limited)]
async fn the_limit_counts_visits_per_ip_address(app: Application) {
    link().await;

    app.get("/throttled1")
        .with_ip([198, 51, 100, 1])
        .await
        .assert_status(301);
    app.get("/throttled1")
        .with_ip([198, 51, 100, 1])
        .await
        .assert_status(301);
    app.get("/throttled1")
        .with_ip([198, 51, 100, 1])
        .await
        .assert_status(429);
    app.get("/throttled1")
        .with_ip([198, 51, 100, 2])
        .await
        .assert_status(301);
}
