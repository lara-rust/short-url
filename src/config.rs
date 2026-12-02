use laravel::config::Section;

use crate::error::ShortUrlError;

/// The default alphabet for generated keys, the same as the PHP package's.
pub const DEFAULT_ALPHABET: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890";

/// The schemes a destination URL may start with when the application lists none.
pub const DEFAULT_ALLOWED_URL_SCHEMES: [&str; 2] = ["http://", "https://"];

/// The package's configuration, the counterpart of the PHP package's `config/short-url.php`.
///
/// Each field reads an environment variable. The application may also change it in code with
/// `config.section_mut::<ShortUrlConfig>()` in `with_config`.
#[derive(Debug, Clone, Section)]
pub struct ShortUrlConfig {
    /// The path before the key: `/short/{key}`. An empty prefix or `/` serves `/{key}`.
    #[env("SHORT_URL_PREFIX", default = "short")]
    pub prefix: String,

    /// Don't register the default route, so the application registers [`crate::routes`] itself.
    #[env("SHORT_URL_DISABLE_DEFAULT_ROUTE", default = false)]
    pub disable_default_route: bool,

    /// The base of `default_short_url`. Without it, the application's `APP_URL`.
    #[env("SHORT_URL_DEFAULT_URL")]
    pub default_url: Option<String>,

    /// Whether new links forward the visitor's query string, unless the builder says otherwise.
    #[env("SHORT_URL_FORWARD_QUERY_PARAMS", default = false)]
    pub forward_query_params: bool,

    /// Whether new links redirect to `https://` even when their destination says `http://`.
    #[env("SHORT_URL_ENFORCE_HTTPS", default = true)]
    pub enforce_https: bool,

    /// The schemes a destination URL may start with, such as `https://` or `mailto:`. Empty means
    /// [`DEFAULT_ALLOWED_URL_SCHEMES`].
    #[env("SHORT_URL_ALLOWED_URL_SCHEMES", separator = ",")]
    pub allowed_url_schemes: Vec<String>,

    /// The length of generated keys. At least 3.
    #[env("SHORT_URL_KEY_LENGTH", default = 5)]
    pub key_length: usize,

    /// The characters generated keys are made of.
    #[env(
        "SHORT_URL_ALPHABET",
        default = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890"
    )]
    pub alphabet: String,

    /// Whether new links track their visits, unless the builder says otherwise.
    #[env("SHORT_URL_TRACK_VISITS", default = true)]
    pub track_visits: bool,

    /// Whether new links store the visitor's IP address.
    #[env("SHORT_URL_TRACK_IP_ADDRESS", default = true)]
    pub track_ip_address: bool,

    /// Whether new links store the visitor's operating system.
    #[env("SHORT_URL_TRACK_OPERATING_SYSTEM", default = true)]
    pub track_operating_system: bool,

    /// Whether new links store the visitor's operating system version.
    #[env("SHORT_URL_TRACK_OPERATING_SYSTEM_VERSION", default = true)]
    pub track_operating_system_version: bool,

    /// Whether new links store the visitor's browser.
    #[env("SHORT_URL_TRACK_BROWSER", default = true)]
    pub track_browser: bool,

    /// Whether new links store the visitor's browser version.
    #[env("SHORT_URL_TRACK_BROWSER_VERSION", default = true)]
    pub track_browser_version: bool,

    /// Whether new links store the page the visitor came from.
    #[env("SHORT_URL_TRACK_REFERER_URL", default = true)]
    pub track_referer_url: bool,

    /// Whether new links store the visitor's device type.
    #[env("SHORT_URL_TRACK_DEVICE_TYPE", default = true)]
    pub track_device_type: bool,

    /// Store the last `X-Forwarded-For` entry as the visitor's IP address. See [`crate::client_ip`].
    #[env("SHORT_URL_CLIENT_IP_FROM_LAST_FORWARDED", default = false)]
    pub client_ip_from_last_forwarded: bool,

    /// Visits a single IP address may make per minute before getting a `429`. `0`, the default,
    /// turns the limit off, like the PHP package, which has none. The limit counts in the default
    /// cache store.
    #[env("SHORT_URL_REQUESTS_PER_MINUTE", default = 0)]
    pub requests_per_minute: u32,
}

impl ShortUrlConfig {
    /// The prefix without its slashes, or `None` when the route is `/{key}`.
    pub fn route_prefix(&self) -> Option<&str> {
        Some(self.prefix.trim_matches('/')).filter(|prefix| !prefix.is_empty())
    }

    /// The allowed schemes, or the defaults when none are listed.
    pub fn url_schemes(&self) -> Vec<&str> {
        let listed: Vec<&str> = self
            .allowed_url_schemes
            .iter()
            .map(|scheme| scheme.trim())
            .filter(|scheme| !scheme.is_empty())
            .collect();

        if listed.is_empty() {
            DEFAULT_ALLOWED_URL_SCHEMES.to_vec()
        } else {
            listed
        }
    }

    /// Checks the values the PHP package's config validator checks, plus the alphabet. The
    /// provider runs it when the application boots, so a bad value stops the deploy instead of
    /// the first request.
    pub fn validate(&self) -> Result<(), ShortUrlError> {
        if self.key_length < 3 {
            return Err(ShortUrlError::InvalidConfig(
                "The key length must be at least 3.".to_owned(),
            ));
        }

        let mut characters: Vec<char> = self.alphabet.chars().collect();
        characters.sort_unstable();
        characters.dedup();
        if characters.len() < 2 {
            return Err(ShortUrlError::InvalidConfig(
                "The alphabet must have at least 2 different characters.".to_owned(),
            ));
        }

        if characters
            .iter()
            .any(|character| !character.is_ascii_alphanumeric() && !"-_.~".contains(*character))
        {
            return Err(ShortUrlError::InvalidConfig(
                "The alphabet may only have letters, digits and `-_.~`, which a URL path keeps as they are.".to_owned(),
            ));
        }

        if let Some(url) = &self.default_url
            && !(url.starts_with("http://") || url.starts_with("https://"))
        {
            return Err(ShortUrlError::InvalidConfig(
                "The default URL must start with http:// or https://.".to_owned(),
            ));
        }

        if self.route_prefix().is_some_and(|prefix| prefix.contains('{')) {
            return Err(ShortUrlError::InvalidConfig(
                "The prefix can't have a route parameter.".to_owned(),
            ));
        }

        Ok(())
    }
}
