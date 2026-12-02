use laravel::http::middleware::Throttle;
use laravel::routing::Router;

use crate::config::ShortUrlConfig;
use crate::handler;

/// Registers `GET /{prefix}/{key}` (or `GET /{key}` without a prefix) with the rate limit, if any.
///
/// The provider calls it unless `disable_default_route` is on. Call it yourself to put the route
/// inside a group of your own, such as one with a domain or middleware:
///
/// ```ignore
/// use short_url::ShortUrlConfig;
///
/// Application::configure()
///     .with_config(|config, _| {
///         config.section_mut::<ShortUrlConfig>().disable_default_route = true;
///     })
///     .with_routing(|routing, config| {
///         let short_urls = config.section::<ShortUrlConfig>().clone();
///         routing.routes(move |route| {
///             route.domain("s.example.com").group(|route| short_url::routes(route, &short_urls));
///         });
///     })
/// ```
pub fn routes(route: &mut Router, config: &ShortUrlConfig) {
    let path = match config.route_prefix() {
        Some(prefix) => format!("/{prefix}/{{key}}"),
        None => "/{key}".to_owned(),
    };

    let redirect = route.get(&path, handler::redirect);

    if config.requests_per_minute > 0 {
        redirect.middleware(Throttle::per_minute(config.requests_per_minute).bucket("short-url"));
    }
}
