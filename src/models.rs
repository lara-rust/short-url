use laravel::model::model;
use laravel::time::Timestamp;

/// A short URL, in the `short_urls` table of `ashallendesign/short-url` 8.x. The `#[default]`
/// columns have a database default, so `create!` may leave them out.
#[model(table = "short_urls")]
pub struct ShortUrl {
    pub id: i64,
    pub destination_url: String,
    pub url_key: String,
    pub default_short_url: String,
    pub single_use: bool,
    #[default]
    pub forward_query_params: bool,
    pub track_visits: bool,
    #[default]
    pub redirect_status_code: i32,
    #[default]
    pub track_ip_address: bool,
    #[default]
    pub track_operating_system: bool,
    #[default]
    pub track_operating_system_version: bool,
    #[default]
    pub track_browser: bool,
    #[default]
    pub track_browser_version: bool,
    #[default]
    pub track_referer_url: bool,
    #[default]
    pub track_device_type: bool,
    pub activated_at: Option<Timestamp>,
    pub deactivated_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

/// A visit to a short URL. Every visit gets a row, even when the link tracks nothing.
#[model(table = "short_url_visits")]
pub struct ShortUrlVisit {
    pub id: i64,
    pub short_url_id: i64,
    pub ip_address: Option<String>,
    pub operating_system: Option<String>,
    pub operating_system_version: Option<String>,
    pub browser: Option<String>,
    pub browser_version: Option<String>,
    pub visited_at: Timestamp,
    pub referer_url: Option<String>,
    pub device_type: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
