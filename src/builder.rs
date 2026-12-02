//! Creating short URLs, like the PHP package's `Builder`.
//!
//! ```ignore
//! use short_url::ShortUrl;
//!
//! let link = ShortUrl::builder()
//!     .destination_url("https://example.com/checkout")
//!     .single_use(true)
//!     .redirect_status_code(302)
//!     .make()
//!     .await?;
//!
//! println!("{}", link.default_short_url);
//! ```
//!
//! Each option left unset takes its value from [`ShortUrlConfig`], as in PHP. The rules are PHP's
//! too, with its messages: the destination must start with an allowed scheme, the status must be a
//! redirect, activation and deactivation can't be in the past, and the key must be free.

use std::sync::Arc;

use laravel::model::create;
use laravel::time::Timestamp;

use crate::config::ShortUrlConfig;
use crate::error::ShortUrlError;
use crate::keys::{KeyGenerator, RandomKeyGenerator};
use crate::models::ShortUrl;
use crate::php_query::url_encode;

/// Builds and stores a new short URL. Start with [`ShortUrl::builder`].
#[derive(Clone, Default)]
pub struct Builder {
    destination_url: Option<String>,
    url_key: Option<String>,
    single_use: bool,
    secure: Option<bool>,
    forward_query_params: Option<bool>,
    track_visits: Option<bool>,
    track_ip_address: Option<bool>,
    track_operating_system: Option<bool>,
    track_operating_system_version: Option<bool>,
    track_browser: Option<bool>,
    track_browser_version: Option<bool>,
    track_referer_url: Option<bool>,
    track_device_type: Option<bool>,
    redirect_status_code: Option<u16>,
    activate_at: Option<Timestamp>,
    deactivate_at: Option<Timestamp>,
    key_generator: Option<Arc<dyn KeyGenerator>>,
    config: Option<ShortUrlConfig>,
}

impl ShortUrl {
    /// A builder for a new short URL.
    pub fn builder() -> Builder {
        Builder::default()
    }
}

impl Builder {
    /// Where the short URL redirects. It must start with an allowed scheme (`http://` or `https://`
    /// unless `allowed_url_schemes` says otherwise).
    pub fn destination_url(mut self, url: impl Into<String>) -> Self {
        self.destination_url = Some(url.into());
        self
    }

    /// A key of your own instead of a generated one. It's stored URL-encoded, like PHP's
    /// `urlencode`, so `spring sale` becomes `spring+sale`.
    pub fn url_key(mut self, key: impl Into<String>) -> Self {
        self.url_key = Some(key.into());
        self
    }

    /// Answer only the first visit; later visits get a `404`.
    pub fn single_use(mut self, single_use: bool) -> Self {
        self.single_use = single_use;
        self
    }

    /// Turn `http://` into `https://` in the destination. Defaults to `enforce_https`.
    pub fn secure(mut self, secure: bool) -> Self {
        self.secure = Some(secure);
        self
    }

    /// Forward the visitor's query string to the destination. Defaults to `forward_query_params`.
    pub fn forward_query_params(mut self, forward: bool) -> Self {
        self.forward_query_params = Some(forward);
        self
    }

    /// Store tracking data on each visit. Defaults to `track_visits`. Without it, the `track_*`
    /// fields are kept but nothing is stored.
    pub fn track_visits(mut self, track: bool) -> Self {
        self.track_visits = Some(track);
        self
    }

    /// Store the visitor's IP address.
    pub fn track_ip_address(mut self, track: bool) -> Self {
        self.track_ip_address = Some(track);
        self
    }

    /// Store the visitor's operating system.
    pub fn track_operating_system(mut self, track: bool) -> Self {
        self.track_operating_system = Some(track);
        self
    }

    /// Store the visitor's operating system version.
    pub fn track_operating_system_version(mut self, track: bool) -> Self {
        self.track_operating_system_version = Some(track);
        self
    }

    /// Store the visitor's browser.
    pub fn track_browser(mut self, track: bool) -> Self {
        self.track_browser = Some(track);
        self
    }

    /// Store the visitor's browser version.
    pub fn track_browser_version(mut self, track: bool) -> Self {
        self.track_browser_version = Some(track);
        self
    }

    /// Store the page the visitor came from.
    pub fn track_referer_url(mut self, track: bool) -> Self {
        self.track_referer_url = Some(track);
        self
    }

    /// Store the visitor's device type: `desktop`, `mobile`, `tablet` or `robot`.
    pub fn track_device_type(mut self, track: bool) -> Self {
        self.track_device_type = Some(track);
        self
    }

    /// The redirect's status, from 300 to 399. Defaults to `301`.
    pub fn redirect_status_code(mut self, status: u16) -> Self {
        self.redirect_status_code = Some(status);
        self
    }

    /// When the short URL starts working. Defaults to now; it can't be in the past.
    pub fn activate_at(mut self, at: impl Into<Timestamp>) -> Self {
        self.activate_at = Some(at.into());
        self
    }

    /// When the short URL stops working. It can't be in the past or before the activation.
    pub fn deactivate_at(mut self, at: impl Into<Timestamp>) -> Self {
        self.deactivate_at = Some(at.into());
        self
    }

    /// Use your own key generator instead of [`RandomKeyGenerator`].
    pub fn key_generator(mut self, generator: impl KeyGenerator + 'static) -> Self {
        self.key_generator = Some(Arc::new(generator));
        self
    }

    /// Use this configuration instead of the application's, such as a second domain with its own
    /// `default_url` and prefix.
    pub fn using_config(mut self, config: ShortUrlConfig) -> Self {
        self.config = Some(config);
        self
    }

    /// Checks the options, stores the short URL and returns it.
    ///
    /// # Errors
    ///
    /// A [`ShortUrlError`] when an option breaks a rule or the key is taken, or the database's
    /// error.
    pub async fn make(self) -> laravel::Result<ShortUrl> {
        let config = self
            .config
            .clone()
            .unwrap_or_else(|| laravel::config().section::<ShortUrlConfig>().clone());
        let now = laravel::now().timestamp();

        let destination = self.destination(&config)?;
        let redirect_status_code = self.redirect_status()?;
        let (activated_at, deactivated_at) = self.schedule(now)?;
        let url_key = self.key(&config).await?;

        let short_url = create!(ShortUrl {
            destination_url: destination,
            default_short_url: default_short_url(&config, &url_key),
            url_key: url_key,
            single_use: self.single_use,
            forward_query_params: self.forward_query_params.unwrap_or(config.forward_query_params),
            track_visits: self.track_visits.unwrap_or(config.track_visits),
            redirect_status_code: i32::from(redirect_status_code),
            track_ip_address: self.track_ip_address.unwrap_or(config.track_ip_address),
            track_operating_system: self.track_operating_system.unwrap_or(config.track_operating_system),
            track_operating_system_version: self
                .track_operating_system_version
                .unwrap_or(config.track_operating_system_version),
            track_browser: self.track_browser.unwrap_or(config.track_browser),
            track_browser_version: self.track_browser_version.unwrap_or(config.track_browser_version),
            track_referer_url: self.track_referer_url.unwrap_or(config.track_referer_url),
            track_device_type: self.track_device_type.unwrap_or(config.track_device_type),
            activated_at: activated_at,
            deactivated_at: deactivated_at,
        })
        .await?;

        Ok(short_url)
    }

    /// The destination after the scheme check and, when secure, with every `http://` turned into
    /// `https://`, as PHP's `str_replace` does.
    fn destination(&self, config: &ShortUrlConfig) -> Result<String, ShortUrlError> {
        let Some(url) = self.destination_url.clone() else {
            return Err(ShortUrlError::MissingDestination);
        };

        let schemes = config.url_schemes();
        if !schemes.iter().any(|scheme| url.starts_with(scheme)) {
            return Err(ShortUrlError::SchemeNotAllowed(schemes.join(", ")));
        }

        if self.secure.unwrap_or(config.enforce_https) {
            return Ok(url.replace("http://", "https://"));
        }

        Ok(url)
    }

    fn redirect_status(&self) -> Result<u16, ShortUrlError> {
        let status = self.redirect_status_code.unwrap_or(301);

        if (300..=399).contains(&status) {
            Ok(status)
        } else {
            Err(ShortUrlError::InvalidRedirectStatus)
        }
    }

    fn schedule(&self, now: Timestamp) -> Result<(Option<Timestamp>, Option<Timestamp>), ShortUrlError> {
        if self.activate_at.is_some_and(|at| at < now) {
            return Err(ShortUrlError::ActivationInThePast);
        }

        if let Some(deactivate_at) = self.deactivate_at {
            if deactivate_at < now {
                return Err(ShortUrlError::DeactivationInThePast);
            }
            if self.activate_at.is_some_and(|activate_at| deactivate_at < activate_at) {
                return Err(ShortUrlError::DeactivationBeforeActivation);
            }
        }

        Ok((Some(self.activate_at.unwrap_or(now)), self.deactivate_at))
    }

    /// The custom key, URL-encoded and checked, or a new generated key no short URL uses yet.
    async fn key(&self, config: &ShortUrlConfig) -> laravel::Result<String> {
        if let Some(key) = self.url_key.as_deref().filter(|key| !key.is_empty()) {
            let key = url_encode(key);
            if is_taken(&key).await? {
                return Err(ShortUrlError::KeyTaken.into());
            }
            return Ok(key);
        }

        let generator: Arc<dyn KeyGenerator> = self
            .key_generator
            .clone()
            .unwrap_or_else(|| Arc::new(RandomKeyGenerator));

        loop {
            let key = generator.generate(config)?;
            if !is_taken(&key).await? {
                return Ok(key);
            }
        }
    }
}

async fn is_taken(key: &str) -> laravel::Result<bool> {
    ShortUrl::query().filter(ShortUrl::url_key.eq(key)).exists().await
}

/// `default_url` (or `APP_URL`), the prefix and the key, like PHP's `buildDefaultShortUrl`.
pub fn default_short_url(config: &ShortUrlConfig, key: &str) -> String {
    let base = config
        .default_url
        .clone()
        .unwrap_or_else(|| laravel::config().app.url.clone());

    match config.route_prefix() {
        Some(prefix) => format!("{base}/{prefix}/{key}"),
        None => format!("{base}/{key}"),
    }
}
