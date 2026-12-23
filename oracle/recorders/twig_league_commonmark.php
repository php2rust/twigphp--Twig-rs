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
    // No line break at the end.
    "text",
    "text  ",
    "text\\",
    "# title #",
    "- a\n- b",
    "    code",
    "```\ncode",
    "```",
    "> quote",
    "<div>a</div>",
    "<div>a</div>\n\n",
    "<div>a</div>  ",
    "<div>a</div>\r",
    "<div>a</div>\r\n",
    "a\n\n<!-- comment --> b",
    "<!-- open",
    "<script>\nx",
    "- <div>a</div>",
    "> <p>a</p>",
    "<b>inline</b> text",
    "[a]: /b",
    " ",
    // An HTML block and other blocks in a list item.
    "- a\n  <div>b</div>\n",
    "- *a*\n  <div>b</div>\n\n  c\n",
    "- `c`\n  <p>x</p>\n- <b>z</b>\n- <!-- x -->\n  y\n",
    "- a\n\n  <div>b</div>\n- c\n",
    "- a <i>b</i>\n  <div>b</div>\n",
    "- ![i](/i)\n  <div>b</div>\n",
    "- a\n  > q\n",
    "- a\n  - b\n",
    "- a\n  ```\n  c\n  ```\n",
    "- # h\n- ---\n-\n",
    "a\n<div>b</div>\n",
    "> a\n> <div>b</div>\n",
    "# a\n<div>b</div>\n\n<div>c</div>\n",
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
