<?php

/*
 * Generates contract/builder-golden.json from a Laravel PHP application that uses
 * ashallendesign/short-url.
 *
 * Copy this file into the application's tests/Feature directory and run it on its own:
 *
 *     SHORT_URL_BUILDER_CASES=/path/to/contract/builder-cases.json \
 *     SHORT_URL_BUILDER_GOLDEN=/path/to/contract/builder-golden.json \
 *     php artisan test tests/Feature/BuilderGoldenTest.php
 *
 * Each case sets the package's configuration, calls the Builder's methods in a fixed order and
 * writes the stored short URL, or the exception's message, to the golden file. A generated key is
 * random, so the file keeps its length and writes `{key}` in its place in `default_short_url`.
 * Without the environment variables the test is skipped.
 */

use AshAllenDesign\ShortURL\Classes\Builder;
use AshAllenDesign\ShortURL\Exceptions\ShortURLException;
use AshAllenDesign\ShortURL\Models\{ShortURL, ShortURLVisit};
use Illuminate\Support\Carbon;

it('generates the short url builder golden file', function (): void {
    $casesPath = getenv('SHORT_URL_BUILDER_CASES');
    $goldenPath = getenv('SHORT_URL_BUILDER_GOLDEN');

    if (! $casesPath || ! $goldenPath) {
        $this->markTestSkipped('Only runs by hand, to generate the golden file.');
    }

    $spec = json_decode((string) file_get_contents($casesPath), true, flags: JSON_THROW_ON_ERROR);
    $now = Carbon::parse($spec['frozen_now']);

    $results = collect($spec['cases'])->map(function (array $case) use ($spec, $now): array {
        ShortURLVisit::query()->delete();
        ShortURL::query()->delete();
        $this->travelTo($now);

        $settings = array_replace_recursive($spec['base_config'], $case['config']);
        config([
            'app.url' => $spec['app_url'],
            'short-url.prefix' => $settings['prefix'],
            'short-url.default_url' => $settings['default_url'],
            'short-url.forward_query_params' => $settings['forward_query_params'],
            'short-url.enforce_https' => $settings['enforce_https'],
            'short-url.allowed_url_schemes' => $settings['allowed_url_schemes'],
            'short-url.key_length' => $settings['key_length'],
            'short-url.tracking' => $settings['tracking'],
        ]);

        collect($case['existing_keys'])->each(fn (string $key): ShortURL => ShortURL::query()->forceCreate([
            'destination_url' => 'https://example.com/existing',
            'url_key' => $key,
            'default_short_url' => 'https://short.example.test/'.$key,
            'single_use' => false,
            'track_visits' => false,
        ]));

        $build = $case['build'];
        $builder = app(Builder::class);
        $methods = [
            'url_key' => 'urlKey',
            'single_use' => 'singleUse',
            'secure' => 'secure',
            'forward_query_params' => 'forwardQueryParams',
            'track_visits' => 'trackVisits',
            'track_ip_address' => 'trackIPAddress',
            'track_operating_system' => 'trackOperatingSystem',
            'track_operating_system_version' => 'trackOperatingSystemVersion',
            'track_browser' => 'trackBrowser',
            'track_browser_version' => 'trackBrowserVersion',
            'track_referer_url' => 'trackRefererURL',
            'track_device_type' => 'trackDeviceType',
            'redirect_status_code' => 'redirectStatusCode',
        ];

        try {
            if (array_key_exists('destination_url', $build)) {
                $builder->destinationUrl($build['destination_url']);
            }

            collect($methods)
                ->filter(fn (string $method, string $field): bool => array_key_exists($field, $build))
                ->each(function (string $method, string $field) use ($builder, $build): void {
                    $builder->{$method}($build[$field]);
                });

            if (array_key_exists('activate_offset_seconds', $build)) {
                $builder->activateAt($now->copy()->addSeconds($build['activate_offset_seconds']));
            }

            if (array_key_exists('deactivate_offset_seconds', $build)) {
                $builder->deactivateAt($now->copy()->addSeconds($build['deactivate_offset_seconds']));
            }

            $shortUrl = $builder->make()->fresh();
        } catch (ShortURLException $exception) {
            return ['name' => $case['name'], 'error' => $exception->getMessage(), 'short_url' => null];
        }

        $generated = ! array_key_exists('url_key', $build) || $build['url_key'] === '';

        return [
            'name' => $case['name'],
            'error' => null,
            'short_url' => [
                'destination_url' => $shortUrl->destination_url,
                'url_key' => $generated ? null : $shortUrl->url_key,
                'url_key_length' => mb_strlen($shortUrl->url_key),
                'default_short_url' => $generated
                    ? str_replace($shortUrl->url_key, '{key}', $shortUrl->default_short_url)
                    : $shortUrl->default_short_url,
                'single_use' => (bool) $shortUrl->single_use,
                'forward_query_params' => (bool) $shortUrl->forward_query_params,
                'track_visits' => (bool) $shortUrl->track_visits,
                'redirect_status_code' => (int) $shortUrl->redirect_status_code,
                'track_ip_address' => (bool) $shortUrl->track_ip_address,
                'track_operating_system' => (bool) $shortUrl->track_operating_system,
                'track_operating_system_version' => (bool) $shortUrl->track_operating_system_version,
                'track_browser' => (bool) $shortUrl->track_browser,
                'track_browser_version' => (bool) $shortUrl->track_browser_version,
                'track_referer_url' => (bool) $shortUrl->track_referer_url,
                'track_device_type' => (bool) $shortUrl->track_device_type,
                'activated_at' => $shortUrl->activated_at?->toIso8601ZuluString(),
                'deactivated_at' => $shortUrl->deactivated_at?->toIso8601ZuluString(),
            ],
        ];
    })->values()->all();

    file_put_contents($goldenPath, json_encode(['cases' => $results], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE)."\n");

    expect($results)->toHaveCount(count($spec['cases']));
});
