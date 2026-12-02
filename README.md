# Short URLs for Laravel Rust

A [Laravel Rust](https://laravel.com/rust) package that serves short URLs from the same tables and
with the same behavior as [`ashallendesign/short-url`](https://github.com/ash-jc-allen/short-url),
the Laravel PHP package. A PHP application can keep creating links while a Rust service redirects
them, both on one database.

> [!WARNING]
> Laravel Rust is in beta, and so is this package. It pins `laravel-rust` `=0.1.4` and may change
> with each Laravel Rust release before 1.0.

## What it does

`GET /{key}` looks up the key in `short_urls` and then:

- Responds `404` when the link doesn't exist, is single-use and was already visited, isn't active
  yet (`activated_at`) or has expired (`deactivated_at`).
- Stores a row in `short_url_visits` for every visit. With `track_visits`, it also stores the IP
  address, operating system and version, browser and version, referer and device type, each one
  according to its own `track_*` flag.
- Dispatches a `ShortUrlVisited` event.
- Redirects with the link's `redirect_status_code`, forwarding the query string when
  `forward_query_params` is on.

The route runs outside the `web` and `api` groups, so a visit starts no session and sets no cookie.
It also answers `HEAD`, and a `HEAD` request counts as a visit, as it does in PHP.

## Installation

```shell
cargo add lara-short-url --git https://github.com/lara-rust/short-url
```

Register the provider in `src/app.rs`:

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(short_url::ShortUrlServiceProvider);
    })
```

The package uses your application's database connection, so your application enables the driver
(`database-postgres`, `database-mysql` or `database-sqlite`). In `laravel-rust` 0.1.4, a crate that
enables only the `database` feature doesn't compile on its own, so build and test the package
through an application or with `cargo test`, which adds SQLite.

### Sharing the database with a PHP application

When a PHP application already owns `short_urls` and `short_url_visits`, leave the `migrations`
feature off: the package never changes the schema. Set `DB_TIME_PRECISION=0` too. The PHP tables
store whole seconds, and Laravel Rust writes microseconds by default, which PostgreSQL rounds, so a
visit could be stored a second later than it happened.

### Tables for a new install

Enable the `migrations` feature and run `migrate`:

```toml
lara-short-url = { git = "https://github.com/lara-rust/short-url", features = ["migrations"] }
```

### Creating links

The `create` feature adds `short_url::keys::unique_key`, which returns a random 10-character key no
link uses yet.

## Configuration

| Variable | Default | What it does |
| --- | --- | --- |
| `SHORT_URL_REQUESTS_PER_MINUTE` | `0` (off) | Visits per minute from one IP address before a `429` |
| `SHORT_URL_CLIENT_IP_FROM_LAST_FORWARDED` | `false` | Store the last `X-Forwarded-For` entry as the visitor's IP address |

The PHP package has no rate limit, so it's off by default. When you turn it on, it counts in the
default cache store: use Redis or the database when several servers share the limit. Keep in mind
that mobile carriers put many people behind one IP address, so a link sent to thousands of people
at once can reach the limit from a single address.

Turn on `SHORT_URL_CLIENT_IP_FROM_LAST_FORWARDED` behind a load balancer that appends the
connection's address to `X-Forwarded-For`, such as an AWS Application Load Balancer in its default
`append` mode: the last entry is the only one the client can't forge. Trust the load balancer's
network with `middleware.trust_proxies([...])` too, or Laravel removes the header before the package
sees it.

## Compatibility with the PHP package

### Query forwarding

The PHP package forwards `$request->query()`, which has gone through PHP's `parse_str` and Laravel's
`TrimStrings` and `ConvertEmptyStringsToNull` middleware, and rebuilds it with `http_build_query`.
`short_url::php_query` reproduces each step, including the surprising parts:

| Visitor's query | Destination gets |
| --- | --- |
| `?a.b=1&c%20d=2` | `?a_b=1&c_d=2` |
| `?a=&b=2` | `?b=2` |
| `?a=` | `?` (a lone separator) |
| `?ids[]=1&ids[]=2` | `?ids%5B0%5D=1&ids%5B1%5D=2` |
| `?a=%20x%20` | `?a=x` |
| `?a=1&a=2` | `?a=2` |

### User agents

The PHP package parses user agents with `whichbrowser/parser`, which has no Rust version.
`short_url::user_agent` speaks the same vocabulary (`OS X`, `Samsung Internet`, `Chrome Dev`,
`robot`…) with explicit rules, including WhatsApp's link preview, the usual crawlers and HTTP
clients, and phones whose model name contains "bot". It matches PHP on every field for the 227 user
agents in `contract/user-agents.json`: 202 from real traffic and 25 common formats the traffic
didn't include. The rules were written from that sample, so a user agent unlike them may be stored
differently than PHP would store it.

### The contract

`contract/cases.json` describes 43 requests: query forwarding, destinations with a fragment,
single-use links, activation and expiry at the exact second, tracking flags, keys with `+`, accents
and underscores, a trailing slash, `HEAD` requests and forwarded addresses. `contract/golden.json` is what the PHP package answered for each one
(status, `Location` and the stored visit), and `tests/contract.rs` requires the same answers from
this package. `contract/README.md` explains how to regenerate both golden files.

## Testing

```shell
cargo test
```

The tests run on SQLite. To run them on PostgreSQL, as CI also does, point `TEST_DATABASE_URL` at a
database the user can create copies of:

```shell
TEST_DATABASE_URL=postgres://postgres@127.0.0.1/short_url_test cargo test
```

## License

MIT. See [LICENSE.md](LICENSE.md).
