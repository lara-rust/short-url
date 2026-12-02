<?php

/*
 * Generates contract/golden.json from a Laravel PHP application that uses ashallendesign/short-url.
 *
 * Copy this file into the application's tests/Feature directory and run it on its own:
 *
 *     SHORT_URL_CONTRACT_CASES=/path/to/contract/cases.json \
 *     SHORT_URL_CONTRACT_GOLDEN=/path/to/contract/golden.json \
 *     SHORT_URL_CONTRACT_BASE_URL=https://short.example.test \
 *     php artisan test tests/Feature/ContractGoldenTest.php
 *
 * Each case runs against the application's real short URL route, and the status, the Location
 * header and the stored visit are written to the golden file that the Rust tests compare against.
 * Without the environment variables the test is skipped, so it never runs in a normal test suite.
 */

use AshAllenDesign\ShortURL\Models\{ShortURL, ShortURLVisit};
use Illuminate\Http\Middleware\TrustProxies;
use Illuminate\Support\Carbon;

it('generates the short url contract golden file', function (): void {
    $casesPath = getenv('SHORT_URL_CONTRACT_CASES');
    $goldenPath = getenv('SHORT_URL_CONTRACT_GOLDEN');
    $baseUrl = getenv('SHORT_URL_CONTRACT_BASE_URL') ?: 'http://localhost';

    if (! $casesPath || ! $goldenPath) {
        $this->markTestSkipped('Only runs by hand, to generate the golden file.');
    }

    $spec = json_decode((string) file_get_contents($casesPath), true, flags: JSON_THROW_ON_ERROR);
    $now = Carbon::parse($spec['frozen_now']);

    // Behind a load balancer the application trusts the proxy, so X-Forwarded-For is read.
    TrustProxies::at('*');

    $results = collect($spec['cases'])->map(function (array $case) use ($spec, $now, $baseUrl): array {
        ShortURLVisit::query()->delete();
        ShortURL::query()->delete();
        $this->travelTo($now);

        collect($case['links'])->each(function (array $link) use ($now, $baseUrl): void {
            $track = data_get($link, 'track');
            $tracks = fn (string $field): bool => $track === null ? true : (bool) data_get($track, $field, false);

            $shortUrl = ShortURL::query()->forceCreate([
                'destination_url' => $link['destination_url'],
                'url_key' => $link['url_key'],
                'default_short_url' => $baseUrl.'/'.$link['url_key'],
                'single_use' => data_get($link, 'single_use', false),
                'forward_query_params' => data_get($link, 'forward_query_params', true),
                'track_visits' => data_get($link, 'track_visits', true),
                'redirect_status_code' => data_get($link, 'redirect_status_code', 301),
                'track_ip_address' => $tracks('ip_address'),
                'track_operating_system' => $tracks('operating_system'),
                'track_operating_system_version' => $tracks('operating_system_version'),
                'track_browser' => $tracks('browser'),
                'track_browser_version' => $tracks('browser_version'),
                'track_referer_url' => $tracks('referer_url'),
                'track_device_type' => $tracks('device_type'),
                'activated_at' => $now->copy()->addSeconds(data_get($link, 'activated_offset_seconds', -86400)),
                'deactivated_at' => array_key_exists('deactivated_offset_seconds', $link)
                    ? $now->copy()->addSeconds($link['deactivated_offset_seconds'])
                    : null,
            ]);

            collect(range(1, max(1, (int) data_get($link, 'prior_visits', 0))))
                ->filter(fn (): bool => data_get($link, 'prior_visits', 0) > 0)
                ->each(fn (): ShortURLVisit => ShortURLVisit::query()->forceCreate([
                    'short_url_id' => $shortUrl->id,
                    'visited_at' => $now->copy()->subMinute(),
                ]));
        });

        $request = $case['request'];
        $headers = array_merge(['User-Agent' => $spec['default_user_agent']], data_get($request, 'headers', []));
        $lastVisitId = (int) ShortURLVisit::query()->max('id');
        $visitsBefore = ShortURLVisit::query()->count();

        $response = $this
            ->withServerVariables(['REMOTE_ADDR' => data_get($request, 'ip', $spec['default_ip'])])
            ->call(
                data_get($request, 'method', 'GET'),
                $baseUrl.$request['path'],
                server: $this->transformHeadersToServerVars($headers),
            );

        $visit = ShortURLVisit::query()->where('id', '>', $lastVisitId)->first();

        return [
            'name' => $case['name'],
            'status' => $response->getStatusCode(),
            'location' => $response->headers->get('Location'),
            'visits_recorded' => ShortURLVisit::query()->count() - $visitsBefore,
            'visit' => $visit === null ? null : [
                'ip_address' => $visit->ip_address,
                'operating_system' => $visit->operating_system,
                'operating_system_version' => $visit->operating_system_version,
                'browser' => $visit->browser,
                'browser_version' => $visit->browser_version,
                'referer_url' => $visit->referer_url,
                'device_type' => $visit->device_type,
                'visited_at' => $visit->visited_at?->toIso8601ZuluString(),
            ],
        ];
    })->values()->all();

    file_put_contents($goldenPath, json_encode(['cases' => $results], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE)."\n");

    expect($results)->toHaveCount(count($spec['cases']));
});
