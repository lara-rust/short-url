# Short URLs for Laravel Rust

A [Laravel Rust](https://laravel.com/rust) package for creating and serving short URLs, compatible
with the tables and the behavior of [`ashallendesign/short-url`](https://github.com/ash-jc-allen/short-url),
the Laravel PHP package. A PHP application and a Rust service can share one database: either can
create links, and either can redirect them.

This package is a Rust counterpart of `ashallendesign/short-url` by [Ash Allen](https://ashallendesign.co.uk),
the package we use in our Laravel PHP application. It follows its design, its documentation and its
behavior, measured on the real package. It isn't an official port: see [credits](#credits).

> [!WARNING]
> Laravel Rust is in beta, and so is this package. It pins `laravel-rust` `=0.1.4` and may change
> with each Laravel Rust release before 1.0.

- [Overview](#overview)
- [Installation](#installation)
- [Creating short URLs](#creating-short-urls)
- [Serving short URLs](#serving-short-urls)
- [Tracking visits](#tracking-visits)
- [Configuration](#configuration)
- [Model helpers](#model-helpers)
- [Model factory](#model-factory)
- [Events](#events)
- [Rate limiting](#rate-limiting)
- [Behind a load balancer](#behind-a-load-balancer)
- [Compatibility with the PHP package](#compatibility-with-the-php-package)
- [Performance](#performance)
- [Testing](#testing)
- [Credits](#credits)
- [License](#license)

## Overview

```rust
let link = ShortUrl::builder()
    .destination_url("https://example.com/spring-sale")
    .make()
    .await?;

// https://your-app.test/short/aB3xY
println!("{}", link.default_short_url);
```

A visit to `/short/{key}` stores a row in `short_url_visits` and redirects to the destination,
forwarding the query string when the link asks for it. Links can be single-use, start and stop
working at given times, and track the visitor's IP address, operating system, browser, referer and
device type.

## Installation

Laravel Rust needs Rust 1.99 or later. Add the package to your application:

```shell
cargo add lara-short-url --git https://github.com/lara-rust/short-url --features create,migrations
```

The features are optional:

| Feature | Adds |
| --- | --- |
| `create` | The [builder](#creating-short-urls) and the key generator. Leave it off in a service that only redirects. |
| `migrations` | The `short_urls` and `short_url_visits` tables, for a new install. |

Register the provider in `src/app.rs`:

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(short_url::ShortUrlServiceProvider);
    })
```

The package uses your application's database connection, so your application enables the driver
(`database-postgres`, `database-mysql` or `database-sqlite`). In `laravel-rust` 0.1.4, a crate that
enables only the `database` feature doesn't compile on its own, so build the package through an
application or with `cargo test`, which adds SQLite and PostgreSQL.

### A new install

With the `migrations` feature, run your migrations:

```shell
laravel migrate
```

### Sharing the database with a PHP application

When a PHP application with `ashallendesign/short-url` already owns the tables, leave the
`migrations` feature off: the package never changes the schema. Then:

- Set `DB_TIME_PRECISION=0`. The PHP tables store whole seconds and Laravel Rust writes
  microseconds by default, which PostgreSQL rounds, so a visit could be stored a second late.
- Match the PHP configuration: `SHORT_URL_PREFIX` with its `prefix` (`/` if it's `null`), and the
  tracking defaults if you create links from Rust.

## Creating short URLs

The builder needs the `create` feature. Every option you don't set takes its value from the
[configuration](#configuration).

### A custom key

Without a key, the package generates a random one. To choose it yourself:

```rust
let link = ShortUrl::builder()
    .destination_url("https://example.com/spring-sale")
    .url_key("spring-sale")
    .make()
    .await?;

// https://your-app.test/short/spring-sale
```

Keys are unique, and they're stored URL-encoded like PHP's `urlencode`: `spring sale` becomes
`spring+sale`, and `promoción` becomes `promoci%C3%B3n`.

### Single use

A single-use link redirects its first visitor and answers `404` after that:

```rust
ShortUrl::builder()
    .destination_url("https://example.com/invite/42")
    .single_use(true)
    .make()
    .await?;
```

### Enforcing HTTPS

With `enforce_https` on (the default), or `.secure(true)`, every `http://` in the destination becomes
`https://`. Turn it off for a single link with `.secure(false)`.

### Forwarding the query string

With `.forward_query_params(true)`, a visit to `/short/{key}?utm_source=mail` redirects to the
destination with `utm_source=mail` added. If the destination already has a query string, the
visitor's parameters follow it after `&`. See [query forwarding](#query-forwarding) for the details
PHP adds.

### The redirect status

Links redirect with `301` unless you choose another redirect status, from `300` to `399`:

```rust
ShortUrl::builder()
    .destination_url("https://example.com")
    .redirect_status_code(302)
    .make()
    .await?;
```

Browsers cache a `301`, so a returning visitor may skip the short URL, and its visit and event,
entirely. Use `302` when every visit should count.

### Activation and deactivation times

A link may start and stop working at given times, such as a campaign that runs for a week. Neither
time may be in the past, and the deactivation can't come before the activation:

```rust
use laravel::time::ToSpan;

let starts = laravel::now().timestamp() + 24.hours();

ShortUrl::builder()
    .destination_url("https://example.com/campaign")
    .activate_at(starts)
    .deactivate_at(starts + 168.hours())
    .make()
    .await?;
```

Before its activation and after its deactivation, the link answers `404`. Without an activation
time, a link is active from the moment it's created.

### Tracking options

Each link stores its own tracking flags. The [configuration](#configuration) sets the defaults, and
the builder overrides them:

```rust
ShortUrl::builder()
    .destination_url("https://example.com")
    .track_visits(true)
    .track_ip_address(false)
    .track_referer_url(true)
    .make()
    .await?;
```

The flags are `track_visits`, `track_ip_address`, `track_operating_system`,
`track_operating_system_version`, `track_browser`, `track_browser_version`, `track_referer_url` and
`track_device_type`. The fields are only stored while `track_visits` is on.

### Your own key generator

Implement `KeyGenerator` to make keys your way. The builder asks again while a key is taken:

```rust
use short_url::keys::KeyGenerator;
use short_url::ShortUrlConfig;

struct Prefixed;

impl KeyGenerator for Prefixed {
    fn generate(&self, config: &ShortUrlConfig) -> laravel::Result<String> {
        Ok(format!("mx-{}", short_url::keys::random_key(&config.alphabet, config.key_length)?))
    }
}

ShortUrl::builder()
    .destination_url("https://example.com")
    .key_generator(Prefixed)
    .make()
    .await?;
```

### Another configuration

`.using_config(config)` builds with a configuration other than the application's, such as a second
domain with its own `default_url` and prefix.

### Errors

`make` returns a `ShortUrlError` when an option breaks a rule, with the PHP package's message.
Returned from a handler with `?`, it responds with its status:

| Error | Status | When |
| --- | --- | --- |
| `MissingDestination` | 422 | No destination was set |
| `SchemeNotAllowed` | 422 | The destination doesn't start with an allowed scheme |
| `InvalidRedirectStatus` | 422 | The status isn't between 300 and 399 |
| `ActivationInThePast` | 422 | The activation time has passed |
| `DeactivationInThePast` | 422 | The deactivation time has passed |
| `DeactivationBeforeActivation` | 422 | The deactivation comes before the activation |
| `KeyTaken` | 409 | Another link uses the key |

## Serving short URLs

### The default route

The provider registers `GET /short/{key}`, outside the `web` and `api` groups, so a visit starts no
session and sets no cookie. Change the prefix with `SHORT_URL_PREFIX`, such as `s` for `/s/{key}`,
or set it to `/` to serve `/{key}`. The route answers `HEAD` too, and a `HEAD` request counts as a
visit, as it does in PHP.

A visit to an unknown key, a used single-use link, or a link outside its active times gets a `404`
and stores nothing.

### Registering the route yourself

To put the route inside a group of your own, such as one with a domain or middleware, turn off the
default route and call `short_url::routes`:

```rust
use short_url::ShortUrlConfig;

Application::configure()
    .with_config(|config, _| {
        config.section_mut::<ShortUrlConfig>().disable_default_route = true;
    })
    .with_routing(|routing, config| {
        let short_urls = config.section::<ShortUrlConfig>().clone();
        routing.routes(move |route| {
            route.domain("s.example.com").group(|route| short_url::routes(route, &short_urls));
        });
    })
```

The PHP package's `short-url.middleware` option adds middleware to its route. Here, register the
route inside a group instead. In the `web` group it runs like a route in a Laravel PHP application's
`routes/web.php`: every visit starts a session, stores it with the configured driver and sets the
session and `XSRF-TOKEN` cookies, which costs two more queries per visit with the `database` driver
(see [Performance](#performance)):

```rust
.with_routing(|routing, config| {
    let short_urls = config.section::<ShortUrlConfig>().clone();
    routing.web(move |route| short_url::routes(route, &short_urls));
})
```

## Tracking visits

Every visit stores a row in `short_url_visits` with its time, even when the link tracks nothing.
While `track_visits` is on, each field whose flag is on is stored too:

| Field | Example |
| --- | --- |
| `ip_address` | `198.51.100.7`, see [behind a load balancer](#behind-a-load-balancer) |
| `operating_system`, `operating_system_version` | `iOS`, `18.7` |
| `browser`, `browser_version` | `Safari`, `27.2` |
| `referer_url` | The page the visitor came from |
| `device_type` | `desktop`, `mobile`, `tablet` or `robot` |

Robots store no operating system. The user agent values follow the PHP package's parser,
`whichbrowser/parser`: see [user agents](#user-agents).

## Configuration

Every setting reads an environment variable. Your application may also change them in code:

```rust
use short_url::ShortUrlConfig;

Application::configure()
    .with_config(|config, _| {
        let short_urls = config.section_mut::<ShortUrlConfig>();
        short_urls.prefix = "s".to_owned();
        short_urls.key_length = 8;
    })
```

| Variable | Default | What it does |
| --- | --- | --- |
| `SHORT_URL_PREFIX` | `short` | The path before the key. `/` serves `/{key}`. |
| `SHORT_URL_DISABLE_DEFAULT_ROUTE` | `false` | Don't register the route; [register it yourself](#registering-the-route-yourself). |
| `SHORT_URL_DEFAULT_URL` | `APP_URL` | The base of `default_short_url`. |
| `SHORT_URL_FORWARD_QUERY_PARAMS` | `false` | New links forward the query string. |
| `SHORT_URL_ENFORCE_HTTPS` | `true` | New links turn `http://` into `https://`. |
| `SHORT_URL_ALLOWED_URL_SCHEMES` | `http://,https://` | The schemes a destination may start with, separated by commas. |
| `SHORT_URL_KEY_LENGTH` | `5` | The length of generated keys, at least 3. |
| `SHORT_URL_ALPHABET` | letters and digits | The characters of generated keys. |
| `SHORT_URL_TRACK_VISITS` | `true` | New links track visits. |
| `SHORT_URL_TRACK_IP_ADDRESS` | `true` | New links store the IP address. |
| `SHORT_URL_TRACK_OPERATING_SYSTEM` | `true` | New links store the operating system. |
| `SHORT_URL_TRACK_OPERATING_SYSTEM_VERSION` | `true` | New links store its version. |
| `SHORT_URL_TRACK_BROWSER` | `true` | New links store the browser. |
| `SHORT_URL_TRACK_BROWSER_VERSION` | `true` | New links store its version. |
| `SHORT_URL_TRACK_REFERER_URL` | `true` | New links store the referer. |
| `SHORT_URL_TRACK_DEVICE_TYPE` | `true` | New links store the device type. |
| `SHORT_URL_REQUESTS_PER_MINUTE` | `0` (off) | See [rate limiting](#rate-limiting). |
| `SHORT_URL_CLIENT_IP_FROM_LAST_FORWARDED` | `false` | See [behind a load balancer](#behind-a-load-balancer). |

The defaults for new links only apply when a link is created: changing them doesn't change existing
links. The provider checks the configuration when your application boots and stops it with a clear
message when the key length is under 3, the alphabet has fewer than 2 characters or characters a URL
would change, or `SHORT_URL_DEFAULT_URL` doesn't start with `http://` or `https://`.

## Model helpers

```rust
use short_url::ShortUrl;

let link = ShortUrl::find_by_key("spring-sale").await?;
let links = ShortUrl::find_by_destination_url("https://example.com").await?;

if let Some(link) = link {
    link.tracking_enabled();        // track_visits
    link.tracking_fields();         // ["ip_address", "browser", ...], in the PHP package's order
    let visits = link.visits().await?;
    let same_link = visits[0].short_url().await?;
}
```

## Model factory

`ShortUrl::factory()` makes links for your tests, like the PHP package's factory: a random
destination and 10-character key, random flags, a `301` or a `302`, active from now.

```rust
let link = ShortUrl::factory().create().await?;
let expired = ShortUrl::factory().deactivated().create().await?;
let inactive = ShortUrl::factory().inactive().create().await?;
```

`deactivated` expired a day ago. `inactive` has neither an activation nor a deactivation time, and,
as in PHP, such a link still redirects.

## Events

Each visit dispatches `ShortUrlVisited`, with the link's and the visit's IDs, after the visit is
stored:

```rust
use laravel::event::{Event, listener};
use short_url::ShortUrlVisited;

#[listener]
pub async fn count_visit(event: Event<ShortUrlVisited>) {
    tracing::info!(short_url_id = event.short_url_id, visit_id = event.visit_id, "Short URL visited");
}
```

A `404` dispatches nothing.

## Rate limiting

The PHP package has no rate limit, so it's off. `SHORT_URL_REQUESTS_PER_MINUTE` turns on a limit
per IP address, counted in your default cache store: use Redis or the database when several servers
share it. Mobile carriers put many people behind one address, so a link sent to thousands of people
at once can reach the limit from a single one.

## Behind a load balancer

By default, the stored address is Laravel's `request.ip()`, so your
[trusted proxies](https://laravel.com/rust/docs/middleware#trusting-proxies) decide it.

Behind a load balancer that appends the connection's address to the end of `X-Forwarded-For`, such
as an AWS Application Load Balancer in its default `append` mode, the last entry is the only one the
client can't forge. `SHORT_URL_CLIENT_IP_FROM_LAST_FORWARDED=true` stores that entry, and the
connection's address when the last entry isn't an address. Trust the load balancer's network too, or
Laravel removes the header before the package sees it:

```rust
.with_middleware(|middleware, _| {
    middleware.trust_proxies(["10.0.0.0/8"]);
})
```

## Compatibility with the PHP package

Every case below was measured on the real PHP package (`ashallendesign/short-url` 8.5.0,
`whichbrowser/parser` 2.1.8, Laravel 13, PHP 8.5.12) on December 1, 2026, and its answers are in `contract/`.
The tests run the same cases against this package and require the same answers, on SQLite and on
PostgreSQL. `contract/README.md` describes how they were measured.

### Visits

`contract/cases.json` describes 43 visits: query forwarding, destinations with a fragment,
single-use links, activation and expiry at the exact second, tracking flags, keys with `+`, accents
and underscores, a trailing slash, `HEAD` requests and forwarded addresses. `tests/contract.rs`
compares the status, the `Location` header and the stored visit with `contract/golden.json`.

### Creating links

`contract/builder-cases.json` describes 38 links: generated and custom keys, HTTPS enforcement,
allowed schemes, configuration defaults and overrides, every builder error, prefixes and default
URLs. `tests/builder.rs` compares the stored link, or the error message, with
`contract/builder-golden.json`.

### Query forwarding

The PHP package forwards `$request->query()`, which went through PHP's `parse_str` and Laravel's
`TrimStrings` and `ConvertEmptyStringsToNull`, and rebuilds it with `http_build_query`.
`short_url::php_query` reproduces each step, including the surprising ones:

| Visitor's query | Destination gets |
| --- | --- |
| `?a.b=1&c%20d=2` | `?a_b=1&c_d=2` |
| `?a=&b=2` | `?b=2` |
| `?a=` | `?` (a lone separator) |
| `?ids[]=1&ids[]=2` | `?ids%5B0%5D=1&ids%5B1%5D=2` |
| `?a=%20x%20` | `?a=x` (but `password` isn't trimmed) |
| `?a=1&a=2` | `?a=2` |

### User agents

`short_url::user_agent` speaks `whichbrowser/parser`'s vocabulary (`OS X`, `Samsung Internet`,
`Chrome Dev`, `robot`…) with explicit rules, including WhatsApp's link preview, the usual crawlers
and HTTP clients, and phones whose model name contains "bot". It matches PHP on every field for the
227 user agents in `contract/user-agents.json`: 202 from real traffic and 25 common formats. The
rules were written from that sample, so an unusual user agent may be stored differently than PHP
would store it.

### Differences

| PHP package | This package |
| --- | --- |
| Keys are hashids of the next ID, with a salt | Keys are random, so they can't be guessed or collide between concurrent requests. Bring your own with `KeyGenerator`. |
| `generateKeyUsing($seed)` | Not available: use a custom key or a `KeyGenerator`. |
| `beforeCreate` callback for custom columns | Not available: update your own columns after `make`, in a transaction. |
| `connection` setting | Not available: the package uses the default connection. |
| `validate_config` is opt-in | The configuration is always checked at boot. |
| The builder throws as each option is set | The builder checks every rule in `make`. |
| `when` / `unless` (Conditionable) | Use plain `if`, since the builder is a value: `let builder = if x { builder.single_use(true) } else { builder };` |
| A `prefix` of `''` gives `https://app//key` | A prefix of `''` or `/` means no prefix, like PHP's `null`. |
| No rate limit | An optional one, off by default. |
| `request()->ip()` | `request.ip()`, or the [last forwarded address](#behind-a-load-balancer). |

## Performance

Both packages answered the same visit, three runs each: a tracked link that forwards its query
string, visited by Chrome on Android. That covers finding the key, checking the rules, parsing the
user agent, storing the visit, dispatching the event and redirecting. Each ran it through its
framework's test client, in process, one request at a time, inside a test transaction.

Each package also ran inside its framework's `web` group with the `database` session driver, the
way a route in a Laravel PHP application's `routes/web.php` runs: every visit also reads its session,
stores it, and gets the session and `XSRF-TOKEN` cookies. Every visitor was new, so every visit
inserted a session row, and both tests count the rows afterward.

### On PostgreSQL

Measured on December 2, 2026, on one GitHub Actions runner (2 vCPU AMD EPYC 7763, 7.7 GB) with
PostgreSQL 17.12 on the same machine: `laravel-rust` 0.1.4 on Rust 1.100.1 in release mode, and
`ashallendesign/short-url` 8.5.0 on a new Laravel 13.45 application, PHP 8.5.13 with OPcache on.
Rust ran 10,000 visits and PHP 3,000, each after a warm-up.

| | Mean | p50 | p95 | p99 | Visits per second, one at a time |
| --- | --- | --- | --- | --- | --- |
| This package | 1.70–1.74 ms | 1.68–1.69 ms | 1.76–1.84 ms | 2.1–3.3 ms | about 580 |
| PHP package | 3.04–3.13 ms | 2.98–3.05 ms | 3.27–3.38 ms | 4.3–5.3 ms | about 325 |
| This package, `web` group with a database session | 3.38–4.35 ms | 3.31–4.34 ms | 3.53–5.23 ms | 5.6–6.0 ms | about 230–300 |
| PHP package, `web` group with a database session | 5.46–5.61 ms | 5.30–5.37 ms | 6.25–7.16 ms | 8.0–10.3 ms | about 180 |

Without a session, a visit takes a little more than half the time. With one, it takes 60 to 80 % of
the time: the session adds the same two queries to both, a read and an insert, and those round trips
to PostgreSQL cost the same in either language. The runs with a session spread more here: the first
took 3.4 ms and the next two 4.2 to 4.4 ms.

Laravel's test client keeps the same session handler between requests, so after the first visit
it would run an `UPDATE` that matches no row instead of an `INSERT`. Between visits, the PHP test
flushes and regenerates the session, which is what Laravel Octane does between requests, so each
visit inserts its row as it does in production.

### On SQLite

On a MacBook Pro with an Apple M5 Pro (15 cores) and 24 GB of memory, macOS 27.2, on SQLite:
Rust 1.100.1 in release mode on December 2, and PHP 8.5.12 in the CLI with OPcache and JIT off on
December 1. The PHP route ran in the `web` group with the in-memory session driver of its tests,
which is less work than storing the session in SQLite. Rust ran 10,000 visits and PHP 2,000:

| | Mean | p50 | p95 | p99 | Visits per second, one at a time |
| --- | --- | --- | --- | --- | --- |
| This package | 100–103 µs | 97–98 µs | 117–124 µs | 136–257 µs | about 9,700–10,000 |
| This package, `web` group with a database session | 206–215 µs | 202–204 µs | 235–259 µs | 282–468 µs | about 4,650–4,850 |
| PHP package, `web` group with an in-memory session | 948–998 µs | 917–925 µs | 1.0–1.3 ms | 1.1–2.2 ms | about 1,000–1,050 |

Without a database server in between, the gap is about ten times without a session and about five
with one: what's left is each framework's own work.

### Memory, serving under load

Measured on December 2, 2026, on a GitHub Actions runner (2 vCPU AMD EPYC 9V74, 7.7 GB) with
PostgreSQL 17.12 on the same machine, three runs each. Each package ran as a real HTTP server, with
its route in the `web` group and a database session, and [`wrk`](https://github.com/wg/wrk) sent
the same visit for 30 seconds over 16 connections, after a 5-second warm-up. Every request came from
a new visitor and inserted its session row: in both, the rows matched the requests.

- **This package:** a release binary on `laravel-rust` 0.1.4 and Rust 1.100.1. One process with
  four threads and a pool of 5 database connections.
- **PHP package:** a Laravel 13.45 application on Octane 2.26 with Swoole 6.2.6, PHP 8.5.13 with
  OPcache, 2 workers (one per CPU, Octane's default) and no task workers, started with
  `php artisan octane:start`. That's 7 processes, and the `octane:start` process alone holds 103 MB of RSS.

Memory is the sum over all of the server's processes, sampled every 0.2 seconds, in MB of 1,024 kB.
PSS splits the pages that processes share, such as OPcache's among PHP workers, so it's the closer
measure of what the server takes; RSS counts shared pages once for each process.

| | Idle, PSS | Peak under load, PSS | Peak under load, RSS | Requests per second | p50 | p99 |
| --- | --- | --- | --- | --- | --- | --- |
| This package | 28.0–28.3 MB | 34.6–36.4 MB | 36.8–38.8 MB | 1,575–1,756 | 8.2–8.8 ms | 80–162 ms |
| PHP package on Octane | 193–194 MB | 215–216 MB | 435–451 MB | 191–204 | 67–71 ms | 304–353 ms |

Under the same load, the PHP server takes about six times the memory by PSS and about twelve times
by RSS. The requests per second are what this runner did, with `wrk` and PostgreSQL on the same 2
vCPUs: each PHP worker answers one request at a time, and this package answers all 16 connections at
once.

### Parsing a user agent and forwarding a query

| | M5 Pro | GitHub runner |
| --- | --- | --- |
| `short_url::user_agent::parse` | 0.8 µs | 1.3 µs |
| `whichbrowser/parser` through the PHP package's driver | 97–100 µs | 348–352 µs |
| `short_url::php_query::forward` | 1.2 µs | 1.8 µs |

### What these numbers don't say

- Only the memory section runs a server under load, and its load generator shares the machine.
  The rest has no HTTP server, no TLS and no concurrency: it compares the work each package does for
  one visit. A server's throughput depends on its concurrency, its hardware and its database.
- The database ran on the same machine. Over a network, each query adds its round trip, the same
  for both packages, so the gap per visit shrinks. A database session adds two round trips, in
  either language.
- Every visit ran inside the test's transaction, so none paid for a commit. In production each
  write commits, in both languages.

### Building

- The package and its tests, in debug mode, from scratch: 20 seconds on the M5 Pro. After a change:
  about 2 seconds.
- A service that only redirects, in release mode, from scratch: 48 seconds, for a 27 MB binary.
- Each CI job on GitHub's runners: about 3 and a half minutes.

To run the Rust measurements yourself, on SQLite or with `TEST_DATABASE_URL` on PostgreSQL:

```shell
SHORT_URL_BENCH=1 cargo test --release --test bench -- --nocapture --test-threads 1
```

## Testing

```shell
cargo test
```

The tests run on SQLite. To run them on PostgreSQL, as CI also does, point `TEST_DATABASE_URL` at a
database the user can create copies of:

```shell
TEST_DATABASE_URL=postgres://postgres@127.0.0.1/short_url_test cargo test
```

## Credits

Thank you to [Ash Allen](https://ashallendesign.co.uk) and the
[contributors](https://github.com/ash-jc-allen/short-url/graphs/contributors) of
[`ashallendesign/short-url`](https://github.com/ash-jc-allen/short-url). We rely on it every day in our
Laravel PHP application, and this package exists because it's well designed and well documented:
its builder, its configuration, its tracking and its documentation are the model this one follows.
If you work in PHP, use it.

Thank you also to [Niels Leenheer](https://github.com/WhichBrowser/Parser-PHP), the author of
`whichbrowser/parser`: the user agent values this package stores follow its vocabulary, so they
match the ones the PHP package stores.

Both are MIT licensed. This package doesn't include their code; it reimplements their behavior in
Rust and checks it against them.

## License

MIT. See [LICENSE.md](LICENSE.md).
