use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

use crate::config::ShortUrlConfig;

/// The package's entry point. It reads [`ShortUrlConfig`], registers the default route outside the
/// `web` and `api` groups (a short URL starts no session, sets no cookie and has no prefix of its
/// own), registers the tables with the `migrations` feature, and checks the configuration at boot.
pub struct ShortUrlServiceProvider;

impl ServiceProvider for ShortUrlServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<ShortUrlConfig>().clone();

        if !config.disable_default_route {
            app.routing().routes(move |route| crate::routes(route, &config));
        }

        #[cfg(feature = "migrations")]
        app.migrations().add(laravel::db::migrations!("database/migrations"));
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        app.config()
            .section::<ShortUrlConfig>()
            .validate()
            .map_err(|error| laravel::abort_with(500, error.to_string()))
    }
}
