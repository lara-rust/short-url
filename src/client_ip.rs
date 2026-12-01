//! The IP address a visit stores.
//!
//! By default it's [`Request::ip`], so Laravel's [trusted proxies] decide it.
//!
//! Behind a load balancer that appends the connection's address to the end of `X-Forwarded-For`
//! (an AWS Application Load Balancer in its default `append` mode, for example), the last entry is
//! the only one the client can't forge. Turning on `SHORT_URL_CLIENT_IP_FROM_LAST_FORWARDED` stores
//! that entry, and falls back to the connection's address when the last entry isn't an IP address.
//!
//! Laravel's own rule for a trusted network (the nearest untrusted hop) gives the same address in
//! every case but one: when the last entry is not an address, it skips it and takes the previous
//! one, which the client wrote. The header only reaches the application when the load balancer is
//! a trusted proxy; otherwise Laravel removes it and the connection's address is used.
//!
//! [trusted proxies]: https://laravel.com/rust/docs/middleware#trusting-proxies

use std::net::{IpAddr, SocketAddr};

use laravel::axum::extract::ConnectInfo;
use laravel::http::Request;

/// The visitor's IP address.
pub fn resolve(request: &Request, from_last_forwarded: bool) -> IpAddr {
    if !from_last_forwarded {
        return request.ip();
    }

    last_forwarded(request)
        .or_else(|| peer(request))
        .unwrap_or_else(|| request.ip())
}

/// The last `X-Forwarded-For` entry, if it's an IP address. Several header lines read as one list.
fn last_forwarded(request: &Request) -> Option<IpAddr> {
    let joined = request
        .headers()
        .get_all("x-forwarded-for")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .collect::<Vec<_>>()
        .join(",");

    joined
        .split(',')
        .map(str::trim)
        .rfind(|entry| !entry.is_empty())?
        .parse::<IpAddr>()
        .ok()
        .map(|ip| ip.to_canonical())
}

/// The connection's address, without Laravel's proxy rule.
fn peer(request: &Request) -> Option<IpAddr> {
    request
        .extension::<ConnectInfo<SocketAddr>>()
        .map(|info| info.0.ip().to_canonical())
}
