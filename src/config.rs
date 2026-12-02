use laravel::config::Section;

/// The package's configuration. Each field may be set in the environment, or changed by the
/// application with `config.section_mut::<ShortUrlConfig>()`.
#[derive(Debug, Clone, Section)]
pub struct ShortUrlConfig {
    /// Store the last `X-Forwarded-For` entry as the visitor's IP address. See [`crate::client_ip`].
    #[env("SHORT_URL_CLIENT_IP_FROM_LAST_FORWARDED", default = false)]
    pub client_ip_from_last_forwarded: bool,

    /// Visits a single IP address may make per minute before getting a `429`. `0`, the default,
    /// turns the limit off, like the PHP package, which has none. The limit counts in the default
    /// cache store.
    #[env("SHORT_URL_REQUESTS_PER_MINUTE", default = 0)]
    pub requests_per_minute: u32,
}
