# The contract with the PHP package

The golden files are what `ashallendesign/short-url` answered, so the Rust package can be checked
against the real thing instead of against our reading of its code.

| File | What it holds |
| --- | --- |
| `cases.json` | The requests: links to create, path, headers and IP address |
| `golden.json` | What the PHP package answered for each case |
| `user-agents.json` | Real-world user agents |
| `user-agents.golden.json` | What the PHP package stored for each user agent |

The golden files were generated with `ashallendesign/short-url` 8.5.0, `whichbrowser/parser`
2.1.8 and Laravel 13, on an application that trusts its load balancer and keeps only the last
`X-Forwarded-For` entry. That's why the Rust tests turn on
`SHORT_URL_CLIENT_IP_FROM_LAST_FORWARDED`.

## Regenerating `golden.json`

Copy `generator/ContractGoldenTest.php` into a Laravel PHP application that uses the package, then
run it with the paths and the base URL of its short URL route:

```shell
SHORT_URL_CONTRACT_CASES=/path/to/contract/cases.json \
SHORT_URL_CONTRACT_GOLDEN=/path/to/contract/golden.json \
SHORT_URL_CONTRACT_BASE_URL=https://short.example.test \
php artisan test tests/Feature/ContractGoldenTest.php
```

Without those variables the test is skipped, so it's safe to leave in a test suite.

## Regenerating `user-agents.golden.json`

The script only loads Composer's autoloader, so it runs from any application with the package
installed:

```shell
php generator/ua-golden.php /path/to/app/vendor/autoload.php user-agents.json user-agents.golden.json
```
