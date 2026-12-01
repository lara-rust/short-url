<?php

/*
 * Generates contract/user-agents.golden.json: what ashallendesign/short-url stores for each user
 * agent, using the same driver it uses (ParserPhpDriver over whichbrowser/parser) and the same
 * device type mapping as its Resolver. It only loads Composer's autoloader, so it never touches a
 * database.
 *
 * Usage: php ua-golden.php <vendor/autoload.php> <user-agents.json> <user-agents.golden.json>
 */

declare(strict_types=1);

[, $autoload, $input, $output] = $argv;

require $autoload;

use AshAllenDesign\ShortURL\Classes\UserAgent\ParserPhpDriver;

$deviceType = static fn (ParserPhpDriver $parser): ?string => match (true) {
    $parser->isDesktop() => 'desktop',
    $parser->isMobile() => 'mobile',
    $parser->isTablet() => 'tablet',
    $parser->isRobot() => 'robot',
    default => null,
};

$samples = json_decode((string) file_get_contents($input), true, flags: JSON_THROW_ON_ERROR);

$golden = array_map(static function (array $sample) use ($deviceType): array {
    $parser = (new ParserPhpDriver())->usingUserAgentString($sample['user_agent']);

    return [
        'user_agent' => $sample['user_agent'],
        'expected' => [
            'operating_system' => $parser->getOperatingSystem(),
            'operating_system_version' => $parser->getOperatingSystemVersion(),
            'browser' => $parser->getBrowser(),
            'browser_version' => $parser->getBrowserVersion(),
            'device_type' => $deviceType($parser),
        ],
    ];
}, $samples);

file_put_contents($output, json_encode($golden, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE)."\n");

fwrite(STDOUT, count($golden)." user agents\n");
