<?php
// league/commonmark's CommonMarkConverter, as twig/extra-bundle's
// LeagueCommonMarkConverterFactory builds it, for
// extra/markdown-extra/tests/data/league_commonmark.json
// (scripts/record.sh twig-league-commonmark; the php-demo service: the
// demo's vendor/ has league/commonmark).
//
// For each Markdown input (base64), the HTML (base64) of:
// - "default": new CommonMarkConverter(), as LeagueMarkdown makes it;
// - "strikethrough": the factory's converter with StrikethroughExtension,
//   as twig/extra-bundle's IntegrationTest Kernel registers it.

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/demo/vendor/autoload.php';

use League\CommonMark\CommonMarkConverter;
use League\CommonMark\Extension\Strikethrough\StrikethroughExtension;

$inputs = [
    "# Hello ~~World~~\n",
    "~~strike~~ and ~single~ and ~~~triple~~~\n",
    "a~~b~~c and a ~~ b ~~ c\n",
    "~~*emphasis* inside~~ and *~~strike~~ inside*\n",
    "~~unclosed and ~~~mismatched~~\n",
    "\\~~escaped~~ and `~~code~~`\n",
    "~~two\nlines~~\n",
    "Hello *World*, **bold** and _under_ __score__\n",
    "1. one\n2. two\n\n- a\n- b\n",
    "> quote\n> ~~gone~~\n",
    "```\n~~not here~~\n```\n",
    "<del>raw</del> and <script>x</script>\n",
    "[link](http://example.com) <https://auto.link> [js](javascript:alert(1))\n",
    "line one  \nline two\\\nthree\n",
    "    indented code\n\n---\n\nSetext\n======\n",
    "![img](/a.png \"title\") &amp; &copy; &#35;\n",
    "",
    "~~\n",
    "~~a~~~~b~~\n",
];

$default = new CommonMarkConverter();
$strikethrough = new CommonMarkConverter([]);
$strikethrough->getEnvironment()->addExtension(new StrikethroughExtension());

$cases = [];
foreach ($inputs as $input) {
    $cases[] = [
        'input' => base64_encode($input),
        'default' => base64_encode((string) $default->convert($input)),
        'strikethrough' => base64_encode((string) $strikethrough->convert($input)),
    ];
}

echo json_encode(['league/commonmark' => Composer\InstalledVersions::getPrettyVersion('league/commonmark'), 'cases' => $cases], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
