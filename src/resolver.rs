//! The rules of `AshAllenDesign\ShortURL\Classes\Resolver`: who gets through and what is stored.

use std::net::IpAddr;

use laravel::model::create;
use laravel::time::Timestamp;

use crate::models::{ShortUrl, ShortUrlVisit};
use crate::user_agent;

/// Who is visiting: what the link may store, depending on its tracking flags.
#[derive(Debug, Clone)]
pub struct Visitor<'a> {
    pub ip: IpAddr,
    pub user_agent: Option<&'a str>,
    pub referer: Option<&'a str>,
}

/// `Resolver::shouldAllowAccess`: a single-use link that was already visited, a link that isn't
/// active yet and an expired link get a `404`. At exactly `activated_at` or `deactivated_at`, the
/// visitor still gets through.
pub fn allows_access(link: &ShortUrl, already_visited: bool, now: Timestamp) -> bool {
    if link.single_use && already_visited {
        return false;
    }

    if link.activated_at.is_some_and(|activated_at| now < activated_at) {
        return false;
    }

    !link.deactivated_at.is_some_and(|deactivated_at| now > deactivated_at)
}

/// The visit's fields, each one only when its flag and `track_visits` are both on.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TrackedFields {
    pub ip_address: Option<String>,
    pub operating_system: Option<String>,
    pub operating_system_version: Option<String>,
    pub browser: Option<String>,
    pub browser_version: Option<String>,
    pub referer_url: Option<String>,
    pub device_type: Option<String>,
}

impl TrackedFields {
    pub fn of(link: &ShortUrl, visitor: &Visitor<'_>) -> Self {
        if !link.track_visits {
            return Self::default();
        }

        let agent = user_agent::parse(visitor.user_agent);
        let keep = |enabled: bool, value: Option<String>| value.filter(|_| enabled);

        Self {
            ip_address: keep(link.track_ip_address, Some(visitor.ip.to_string())),
            operating_system: keep(link.track_operating_system, agent.operating_system),
            operating_system_version: keep(link.track_operating_system_version, agent.operating_system_version),
            browser: keep(link.track_browser, agent.browser),
            browser_version: keep(link.track_browser_version, agent.browser_version),
            referer_url: keep(link.track_referer_url, visitor.referer.map(str::to_owned)),
            device_type: keep(link.track_device_type, agent.device_type.map(str::to_owned)),
        }
    }
}

/// Stores the visit. Like in PHP, there's always a row, even when the link tracks nothing.
pub async fn record_visit(link: &ShortUrl, visitor: &Visitor<'_>, now: Timestamp) -> laravel::Result<ShortUrlVisit> {
    let tracked = TrackedFields::of(link, visitor);

    let visit = create!(ShortUrlVisit {
        short_url_id: link.id,
        visited_at: now,
        ip_address: tracked.ip_address,
        operating_system: tracked.operating_system,
        operating_system_version: tracked.operating_system_version,
        browser: tracked.browser,
        browser_version: tracked.browser_version,
        referer_url: tracked.referer_url,
        device_type: tracked.device_type,
    })
    .await?;

    Ok(visit)
}
