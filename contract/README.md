# The contract with the PHP package

These files are what `ashallendesign/short-url` answered, measured on the real PHP package, so this
package is checked against the real thing instead of against a reading of its code.

| File | What it holds |
| --- | --- |
| `cases.json` | 43 visits: the links to create, the path, method, headers and IP address |
| `golden.json` | What the PHP package answered for each visit: status, `Location` and the stored visit |
| `builder-cases.json` | 38 links to build: the configuration, existing keys and builder options |
| `builder-golden.json` | What the PHP package's `Builder` stored for each one, or the message it threw |
| `user-agents.json` | 227 user agents: 202 from real traffic and 25 common formats |
| `user-agents.golden.json` | What the PHP package stored for each user agent |

## How they were measured

On December 1, 2026, each case ran against the PHP package in a Laravel PHP application's test
suite, and its answer was written down as it came:

- `ashallendesign/short-url` 8.5.0, `whichbrowser/parser` 2.1.8, Laravel 13, PHP 8.5.12.
- Visits went through the package's real controller and Laravel's global middleware, with the clock
  frozen at `2026-12-01T12:00:00Z`.
- Links were built with the package's real `Builder`, with the configuration each case sets.
- User agents went through the package's own `ParserPhpDriver` and its device type mapping.
- The application trusts its load balancer and keeps only the last `X-Forwarded-For` entry, which
  is why the Rust tests turn on `SHORT_URL_CLIENT_IP_FROM_LAST_FORWARDED`.
- A generated key is random, so `builder-golden.json` keeps its length and writes `{key}` in its
  place.

The Rust tests (`tests/contract.rs`, `tests/builder.rs` and `tests/user_agents.rs`) run the same
cases against this package and require the same answers.
