use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::middleware::Throttle;

use crate::config::ShortUrlConfig;
use crate::handler;

/// The package's entry point. It registers the configuration and the `GET /{key}` route outside the
/// `web` and `api` groups: a short URL starts no session, sets no cookie and has no prefix.
pub struct ShortUrlServiceProvider;

impl ServiceProvider for ShortUrlServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        let per_minute = app.config().section::<ShortUrlConfig>().requests_per_minute;

        app.routing().routes(move |route| {
            let redirect = route.get("/{key}", handler::redirect);

            if per_minute > 0 {
                redirect.middleware(Throttle::per_minute(per_minute).bucket("short-url"));
            }
        });

        #[cfg(feature = "migrations")]
        app.migrations().add(laravel::db::migrations!("database/migrations"));
    }
}
