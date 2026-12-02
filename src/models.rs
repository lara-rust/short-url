use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::{Timestamp, ToSpan};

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

impl ShortUrl {
    /// The short URL with this key, like PHP's `ShortURL::findByKey`.
    pub async fn find_by_key(key: &str) -> laravel::Result<Option<Self>> {
        Self::first_where(Self::url_key.eq(key)).await
    }

    /// Every short URL that redirects to this destination, like PHP's `findByDestinationURL`.
    pub async fn find_by_destination_url(destination_url: &str) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::destination_url.eq(destination_url))
            .order_by(Self::id.asc())
            .get()
            .await
    }

    /// Whether visits store tracking data, like PHP's `trackingEnabled`.
    pub fn tracking_enabled(&self) -> bool {
        self.track_visits
    }

    /// The fields a visit stores while tracking is enabled, in the PHP package's order, like its
    /// `trackingFields`.
    pub fn tracking_fields(&self) -> Vec<&'static str> {
        [
            (self.track_ip_address, "ip_address"),
            (self.track_operating_system, "operating_system"),
            (self.track_operating_system_version, "operating_system_version"),
            (self.track_browser, "browser"),
            (self.track_browser_version, "browser_version"),
            (self.track_referer_url, "referer_url"),
            (self.track_device_type, "device_type"),
        ]
        .into_iter()
        .filter_map(|(tracked, field)| tracked.then_some(field))
        .collect()
    }

    /// The short URL's visits, oldest first.
    pub async fn visits(&self) -> laravel::Result<Vec<ShortUrlVisit>> {
        ShortUrlVisit::query()
            .filter(ShortUrlVisit::short_url_id.eq(self.id))
            .order_by(ShortUrlVisit::id.asc())
            .get()
            .await
    }
}

impl ShortUrlVisit {
    /// The visited short URL, if it still exists.
    pub async fn short_url(&self) -> laravel::Result<Option<ShortUrl>> {
        ShortUrl::find(self.short_url_id).await
    }
}

/// Short URLs for your tests, like the PHP package's `ShortURLFactory`: a random destination and
/// key, random flags, a `301` or `302`, active from now.
#[factory(ShortUrl)]
pub struct ShortUrlFactory;

impl ShortUrlFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ShortUrl> {
        let url_key = fake.unique().alphanumeric(10);

        create!(ShortUrl {
            destination_url: fake.url(),
            default_short_url: format!("{}/{url_key}", laravel::config().app.url),
            url_key: url_key,
            single_use: fake.boolean(50),
            forward_query_params: fake.boolean(50),
            track_visits: fake.boolean(50),
            redirect_status_code: if fake.boolean(50) { 301 } else { 302 },
            track_ip_address: fake.boolean(50),
            track_operating_system: fake.boolean(50),
            track_operating_system_version: fake.boolean(50),
            track_browser: fake.boolean(50),
            track_browser_version: fake.boolean(50),
            track_referer_url: fake.boolean(50),
            track_device_type: fake.boolean(50),
            activated_at: laravel::now(),
        })
    }

    /// Expired a day ago, like PHP's `deactivated` state.
    pub fn deactivated(self) -> Self {
        self.state(|short_url, _| short_url.deactivated_at(laravel::now().timestamp() - 24.hours()))
    }

    /// With neither an activation nor a deactivation time, like PHP's `inactive` state. Such a link
    /// still redirects: a missing activation time means "active".
    pub fn inactive(self) -> Self {
        self.state(|short_url, _| {
            short_url
                .activated_at(None::<Timestamp>)
                .deactivated_at(None::<Timestamp>)
        })
    }
}
