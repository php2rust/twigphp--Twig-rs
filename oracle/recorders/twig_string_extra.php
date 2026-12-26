<?php
// twig/string-extra vectors (extra/string-extra/tests/data/string_extra.json):
//
// - "classes": for UnicodeString, CodePointString and ByteString (what the
//   `u` filter returns, and what its toCodePointString() and
//   toByteString() return), the public methods in get_class_methods()
//   order, each with its declaring class and its parameters (name, type,
//   default as var_export(), variadic), as Reflection gives them;
// - "templates": the templates below (edge cases of every filter and of
//   the string objects' methods: argument types, errors, escaping), each
//   rendered in its own environment as IntegrationTestCase makes it, with
//   the output or the exception;
// - "fixtures": every case of Tests/Fixtures/*.test, run as
//   Twig\Test\IntegrationTestCase runs it with the extensions of
//   Tests/IntegrationTest.php.
//
// Strings are base64. Errors are "Class: message".
// Output: extra/string-extra/tests/data/string_extra.json
// (scripts/record.sh twig-string-extra).

namespace {
require '/work/upstream/symfony/deprecation-contracts/function.php';
spl_autoload_register(function (string $class): void {
    $roots = [
        'Twig\\Extra\\String\\' => '/work/upstream/twig/twig/extra/string-extra/',
        'Twig\\' => '/work/upstream/twig/twig/src/',
        'Symfony\\Component\\String\\' => '/work/upstream/symfony/string/',
        'Symfony\\Contracts\\Translation\\' => '/work/upstream/symfony/translation-contracts/',
    ];
    foreach ($roots as $prefix => $dir) {
        if (str_starts_with($class, $prefix)) {
            $file = $dir.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
            if (is_file($file)) {
                require $file;
            }

            return;
        }
    }
});
require_once '/work/upstream/twig/twig/src/Resources/core.php';
require_once '/work/upstream/twig/twig/src/Resources/escaper.php';
require_once '/work/upstream/symfony/string/Resources/functions.php';

use Twig\Environment;
use Twig\Extra\String\StringExtension;
use Twig\Loader\ArrayLoader;

function error(\Throwable $e): string
{
    return base64_encode(sprintf('%s: %s', $e::class, $e->getMessage()));
}

$problems = [];
$out = ['classes' => [], 'templates' => [], 'fixtures' => []];

foreach (['Symfony\\Component\\String\\UnicodeString', 'Symfony\\Component\\String\\CodePointString', 'Symfony\\Component\\String\\ByteString'] as $class) {
    $methods = [];
    foreach (get_class_methods($class) as $name) {
        $method = new \ReflectionMethod($class, $name);
        $parameters = [];
        foreach ($method->getParameters() as $parameter) {
            $parameters[] = [
                $parameter->getName(),
                (string) $parameter->getType(),
                $parameter->isDefaultValueAvailable() ? var_export($parameter->getDefaultValue(), true) : null,
                $parameter->isVariadic(),
            ];
        }
        $methods[] = [$name, $method->getDeclaringClass()->getName(), $method->isStatic(), $parameters];
    }
    $out['classes'][$class] = $methods;
}

$templates = [
    // u: the argument, printing, escaping
    '{{ "abc"|u }}',
    '[{{ ""|u }}]',
    '[{{ null|u }}]',
    '{{ 1|u }}',
    '{{ 1.5|u }}',
    '[{{ true|u }}][{{ false|u }}]',
    '{{ [1]|u }}',
    '{{ "\xff"|u }}',
    '{{ "<b>&"|u }}',
    '{{ "<b>&"|u|raw }}',
    '{% autoescape "js" %}{{ "<b>"|u }}{% endautoescape %}',
    '{{ "a"|u|json_encode }}',
    '{{ "é"|u }}',
    '{{ "é"|u.length }}',
    '{{ ("a"|u) ~ "b" }}',
    '{{ "a"|u == "a" ? "y" : "n" }}',
    '{{ "abc"|u|length }}',
    '{{ "abc"|u|upper }}',
    '{{ ""|u is empty ? "y" : "n" }}{{ "a"|u is empty ? "y" : "n" }}',
    '{{ "a,b"|u|split(",")|join("+") }}',
    '{% for c in "abc"|u.chunk %}[{{ c }}]{% endfor %}',
    '{{ "abc"|u("x") }}',
    '{{ "x"|u.foo }}',
    '{{ "x"|u.foo() }}',
    '{{ "x"|u.empty ? "y" : "n" }}{{ ""|u.empty ? "y" : "n" }}',
    '{{ "x"|u.string }}',
    '{{ "x"|u.toString }}',
    '{{ "x"|u.__toString }}',
    '{{ "x"|u.jsonSerialize }}',
    '{{ "x"|u.__serialize|json_encode }}',
    '{{ "x"|u.ignoreCase }}',
    '{{ "x"|u.__construct("y") }}',
    '{{ "x"|u.__clone }}',
    '{{ "x"|u.wrap(["a"])|first }}',
    '{{ "x"|u.unwrap(["a"|u, "b"])|json_encode }}',
    '{{ "x"|u.fromCodePoints(65, 66) }}',
    '{{ "x"|u.truncate(length=1) }}',
    // after, afterLast, before, beforeLast
    '{{ "a.b.c"|u.after(".") }}|{{ "a.b.c"|u.afterLast(".") }}|{{ "a.b.c"|u.before(".") }}|{{ "a.b.c"|u.beforeLast(".") }}',
    '{{ "a.b.c"|u.after(".", true) }}|{{ "a.b.c"|u.afterLast(".", true) }}|{{ "a.b.c"|u.before(".", true) }}|{{ "a.b.c"|u.beforeLast(".", true) }}',
    '{{ "a.b.c"|u.after(".", false, 2) }}|{{ "a.b.c"|u.before(".", false, 2) }}',
    '[{{ "a.b.c"|u.after("x") }}][{{ "a.b.c"|u.before("x") }}][{{ "a.b.c"|u.afterLast("x") }}][{{ "a.b.c"|u.beforeLast("x") }}]',
    '{{ "a-b.c"|u.after([".", "-"]) }}|{{ "a-b.c"|u.before([".", "-"]) }}',
    '{{ "a1b"|u.after(1) }}',
    '{{ "a1b"|u.after(null) }}',
    '{{ "a.b"|u.after(".", "yes") }}',
    '{{ "a.b"|u.after(".", false, "1") }}',
    '{{ "a.b"|u.after(".", false, "x") }}',
    '{{ "a.b"|u.after(".", false, 1.5) }}',
    '{{ "a.b"|u.after() }}',
    '{{ "a.b"|u.after("."|u) }}',
    '{{ "AbA"|u.ignoreCase.after("b") }}',
    // append, prepend, ensureEnd, ensureStart
    '{{ "a"|u.append("b", "c") }}|{{ "a"|u.prepend("b", "c") }}|{{ "a"|u.append }}',
    '{{ "a"|u.append(1, 1.5, true) }}',
    '{{ "a"|u.append(null) }}',
    '{{ "a"|u.append(["b"]) }}',
    '{{ "a"|u.append("\xff") }}',
    '{{ "a"|u.ensureEnd("/") }}|{{ "a/"|u.ensureEnd("/") }}|{{ "a"|u.ensureStart("/") }}|{{ "/a"|u.ensureStart("/") }}',
    // case
    '{{ "foo bar_baz-qux"|u.camel }}|{{ "foo bar_baz-qux"|u.snake }}|{{ "foo bar_baz-qux"|u.kebab }}|{{ "foo bar_baz-qux"|u.pascal }}',
    '{{ "hello world"|u.title }}|{{ "hello world"|u.title(true) }}|{{ "hello world"|u.title("1") }}|{{ "hello world"|u.title(0) }}',
    '{{ "hello world"|u.title(null) }}',
    '{{ "ÉCOLE ß"|u.lower }}|{{ "école ß"|u.upper }}|{{ "Straße ﬁ"|u.folded }}|{{ "Straße ﬁ"|u.folded(false) }}',
    '{{ "i"|u.localeUpper("tr") }}',
    '{{ "i"|u.localeLower("tr") }}',
    '{{ "i"|u.localeTitle("tr") }}',
    '{{ "istanbul IRMAK"|u.localeUpper("tr_TR") }}|{{ "ISTANBUL"|u.localeLower("tr_TR") }}|{{ "istanbul ıspanak"|u.localeTitle("tr") }}',
    '{{ "Ì Í Ĩ į̀"|u.localeLower("lt") }}|{{ "i̇ą"|u.localeUpper("lt") }}|{{ "άέή Αθήνα"|u.localeUpper("el") }}',
    '{{ "ijsland"|u.localeTitle("nl") }}|{{ "ijsland"|u.localeTitle("nl_BE") }}|{{ "straße"|u.localeUpper("de") }}',
    '{{ "École Straße"|u.localeLower("en") }}|{{ "école straße"|u.localeUpper("") }}|{{ "école straße"|u.localeTitle("xx") }}|{{ "école"|u.localeTitle("no-such_locale") }}',
    '{{ "i"|u.toCodePointString.localeUpper("tr") }}',
    '{{ "i"|u.toByteString.localeUpper("tr") }}',
    '{{ "i"|u.localeUpper }}',
    '{{ "i"|u.localeUpper([]) }}',
    '{{ "Wôrķšƥáçè"|u.ascii }}',
    // bytesAt, codePointsAt, chunk, length, width
    '{{ "é"|u.bytesAt(0)|join(",") }}|{{ "é"|u.codePointsAt(0)|join(",") }}|{{ "é"|u.codePointsAt(5)|join(",") }}',
    '{{ "abcde"|u.chunk(2)|join(",") }}|{{ "abcde"|u.chunk|join(",") }}',
    '{{ "abc"|u.chunk(0) }}',
    '{{ "abc"|u.chunk("2")|join(",") }}',
    '{{ "abc"|u.length }}|{{ "日本"|u.width }}|{{ "\e[1mab\e[0m"|u.width }}|{{ "\e[1mab\e[0m"|u.width(false) }}',
    // collapseWhitespace, containsAny, endsWith, startsWith, equalsTo
    '[{{ "  a \n\t b  "|u.collapseWhitespace }}]',
    '{{ "abc"|u.containsAny("b") ? "y" : "n" }}{{ "abc"|u.containsAny(["x", "c"]) ? "y" : "n" }}{{ "abc"|u.containsAny("x") ? "y" : "n" }}',
    '{{ "abc"|u.endsWith("c") ? "y" : "n" }}{{ "abc"|u.endsWith(["x", "bc"]) ? "y" : "n" }}{{ "abc"|u.startsWith("a") ? "y" : "n" }}{{ "abc"|u.startsWith("b") ? "y" : "n" }}',
    '{{ "abc"|u.equalsTo("abc") ? "y" : "n" }}{{ "abc"|u.equalsTo(["x", "abc"]) ? "y" : "n" }}{{ "abc"|u.ignoreCase.equalsTo("ABC") ? "y" : "n" }}',
    '{{ "abc"|u.startsWith("abc"|u) ? "y" : "n" }}',
    '{{ "abc"|u.startsWith(null) }}',
    // indexOf, indexOfLast
    '{{ "abcabc"|u.indexOf("b") }}|{{ "abcabc"|u.indexOf("b", 2) }}|{{ "abcabc"|u.indexOfLast("b") }}|{{ "abcabc"|u.indexOf("x") is null ? "null" }}',
    '{{ "abcabc"|u.indexOf(["c", "b"]) }}|{{ "abcabc"|u.indexOf("b", -2) }}|{{ "éa"|u.indexOf("a") }}',
    // join, repeat, replace, replaceMatches, reverse
    '{{ ", "|u.join(["a", "b", "c"]) }}|{{ ", "|u.join(["a", "b", "c"], " and ") }}|{{ ", "|u.join([]) }}',
    '{{ ", "|u.join("x") }}',
    '{{ "ab"|u.repeat(3) }}|[{{ "ab"|u.repeat(0) }}]',
    '{{ "ab"|u.repeat(-1) }}',
    '{{ "aXbX"|u.replace("X", "-") }}|{{ "a.b"|u.replaceMatches("/[.]/", "+") }}|{{ "ab"|u.replaceMatches("/(a)(b)/", "$2$1") }}',
    '{{ "ab"|u.replaceMatches("/a", "x") }}',
    '{{ "ab"|u.replaceMatches("/a/", "strtoupper") }}',
    // replaceMatches with an arrow function
    '{{ "a1b22"|u.replaceMatches("/[0-9]+/", m => "<" ~ m[0] ~ ">") }}',
    '{{ "a1b22"|u.replaceMatches("/([a-z])([0-9]+)/", m => m[2] ~ m[1]|upper) }}',
    '{{ "ab ac"|u.replaceMatches("/a(?<x>b)?(c)?/", m => m|json_encode) }}',
    '{{ "ab ac"|u.replaceMatches("/(?<first>[a-z])(?<second>[a-z])/", m => m.second ~ m.first) }}',
    '{{ "AbA"|u.ignoreCase.replaceMatches("/a/", m => "x") }}|{{ "abc"|u.replaceMatches("/x/", m => 1) }}',
    '{{ "abc"|u.replaceMatches("/b/", m => "") }}|{{ "e"|u.replaceMatches("/$/", m => "\u{301}").length }}',
    '{{ "abc"|u.replaceMatches("/b/", m => 1) }}',
    '{{ "abc"|u.replaceMatches("/b/", m => null) }}',
    '{{ "abc"|u.replaceMatches("/b/", m => m) }}',
    '{{ "abc"|u.replaceMatches("/b/", m => "x"|u) }}',
    '{{ "abc"|u.replaceMatches("/b/", m => "\xff") }}',
    '{{ "abc"|u.replaceMatches("/b/", m => m[5]) }}',
    '{{ "abc"|u.replaceMatches("/b", m => "x") }}',
    '{{ "abc"|u.replaceMatches([], m => "x") }}',
    '{{ "abc"|u.replaceMatches(to=m => "x", fromRegexp="/b/") }}',
    '{{ "abc"|u.replaceMatches("/b/", m => "x", 3) }}',
    '{{ "abc"|u.toByteString.replaceMatches("/b/", m => 1.5) }}|{{ "abc"|u.toByteString.replaceMatches("/b/", m => null) }}|{{ "abc"|u.toByteString.replaceMatches("/b/", m => "x"|u) }}',
    '{{ "abc"|u.toByteString.replaceMatches("/b/", m => "\xff")|url_encode }}',
    '{{ "abc"|u.toByteString.replaceMatches("/b/", m => m) }}',
    '{{ "abc"|u.toCodePointString.replaceMatches("/b/", m => "x" ~ m[0]) }}',
    '{% set y = "!" %}{{ "abc"|u.replaceMatches("/./", m => m[0] ~ y) }}',
    '{{ "abé"|u.reverse }}',
    // match, split
    '{{ "a1b2"|u.match("/[a-z](\\\\d)/")|json_encode }}|{{ "a1b2"|u.match("/[a-z](\\\\d)/", 2)|json_encode }}|{{ "x"|u.match("/\\\\d/")|json_encode }}',
    '{{ "a1b2"|u.match("/[a-z](\\\\d)/", 1)|json_encode }}',
    '{{ "a1b2"|u.match("/(\\\\d)/", 0, 2)|json_encode }}',
    '{{ "a,b,c"|u.split(",")|join("|") }}|{{ "a,b,c"|u.split(",", 2)|join("|") }}|{{ "a1b2c"|u.split("/\\\\d/", null, 0)|join("|") }}',
    '{{ "a,b"|u.split("") }}',
    '{{ "a,b"|u.split(",", 0) }}',
    // normalize
    '{{ "é"|u.normalize(4)|length }}|{{ "é"|u.normalize(4).length }}|{{ "ﬁ"|u.normalize(32) }}|{{ "ﬁ"|u.normalize(8) }}|{{ "ﬁ"|u.normalize }}',
    '{{ "a"|u.normalize(48) }}',
    '{{ "a"|u.normalize(7) }}',
    // padBoth, padEnd, padStart
    '[{{ "ab"|u.padBoth(6, "-") }}][{{ "ab"|u.padEnd(5) }}][{{ "ab"|u.padStart(5, "xy") }}][{{ "abc"|u.padStart(2) }}]',
    '{{ "ab"|u.padBoth(5, "") }}',
    // slice, splice
    '{{ "abcdef"|u.slice(2) }}|{{ "abcdef"|u.slice(1, 2) }}|{{ "abcdef"|u.slice(-2) }}|{{ "abcdef"|u.slice(0, -1) }}|[{{ "abc"|u.slice(5) }}]',
    '{{ "abcdef"|u.slice("1", "2") }}|{{ "abcdef"|u.slice(1.0) }}|{{ "abcdef"|u.slice(true) }}|{{ "abcdef"|u.slice(1, null) }}',
    '{{ "abcdef"|u.slice(1.5) }}',
    '{{ "abcdef"|u.slice("1x") }}',
    '{{ "abcdef"|u.slice([]) }}',
    '{{ "abcdef"|u.splice("X", 1, 2) }}|{{ "abcdef"|u.splice("X") }}|{{ "abcdef"|u.splice("X", -1) }}',
    // trim
    '[{{ "  a  "|u.trim }}][{{ "  a  "|u.trimStart }}][{{ "  a  "|u.trimEnd }}][{{ "xxaxx"|u.trim("x") }}][{{ "abcba"|u.trim("a-b") }}]',
    '{{ "a.txt"|u.trimSuffix(".txt") }}|{{ "a.txt"|u.trimSuffix([".md", ".txt"]) }}|{{ "/a"|u.trimPrefix("/") }}|{{ "a"|u.trimPrefix("/") }}',
    '{{ "1a"|u.trimPrefix(1) }}|{{ "Xa"|u.ignoreCase.trimPrefix("x") }}',
    // truncate, wordwrap
    '{{ "Lorem ipsum dolor"|u.truncate(8) }}|{{ "Lorem ipsum dolor"|u.truncate(8, "…") }}|{{ "Lorem ipsum dolor"|u.truncate(8, "…", false) }}|{{ "Lorem"|u.truncate(10, "...") }}',
    '{{ "Lorem ipsum dolor"|u.truncate(2, "...") }}|[{{ "Lorem"|u.truncate(0) }}]|{{ "Lorem ipsum"|u.truncate(-3) }}',
    '{{ "Lorem"|u.truncate("x") }}',
    '{{ "Lorem"|u.truncate() }}',
    '{{ "Lorem"|u.truncate(null) }}',
    '{{ "Lorem ipsum"|u.truncate(5, "", 0) }}',
    '{{ "The quick brown fox"|u.wordwrap(10)|nl2br }}|{{ "The quick brown fox"|u.wordwrap(3, "|", true) }}|{{ "Thequickbrownfox"|u.wordwrap(5, "\n", false) }}',
    '{{ "abc"|u.wordwrap(0) }}',
    // conversions
    '{{ "é"|u.toByteString.length }}|{{ "é"|u.toCodePointString.length }}|{{ "é"|u.toUnicodeString.length }}|{{ "é"|u.toByteString("windows-1252").length }}',
    '{{ "é"|u.toByteString.reverse|url_encode }}',
    '{{ "abc"|u.toByteString.upper.append("d") }}|{{ "abc"|u.toCodePointString.title }}',
    '{{ "é"|u.toByteString("x-unknown") }}',
    // plural, singular
    '{{ "cat"|plural }}|{{ "cats"|singular }}|{{ "criterion"|plural }}|{{ "criteria"|singular }}|{{ "sheep"|plural }}|{{ "Person"|plural }}',
    '{{ "index"|plural("en", true)|join(",") }}|{{ "indices"|singular("en", true)|join(",") }}|{{ "cat"|plural(all=true)|length }}',
    '{{ "cheval"|plural("fr") }}|{{ "chevaux"|singular("fr") }}|{{ "luz"|plural("es") }}|{{ "luces"|singular("es") }}',
    '[{{ ""|plural }}][{{ ""|singular }}]',
    '{{ 1|plural }}|{{ 1.5|singular }}|{{ true|plural }}',
    '{{ "cat"|u|plural }}',
    '{{ null|plural }}',
    '{{ null|singular }}',
    '{{ [1]|plural }}',
    '{{ "a"|plural(null) }}',
    '{{ "a"|plural("EN") }}',
    '{{ "a"|singular("de") }}',
    '{{ "a"|plural("en", "x")|join(",") }}',
    '{{ "a"|plural("en", null) }}',
    '{{ "a"|plural("en", [])|join(",") }}',
    '{{ "<b>"|plural }}',
    '{{ "\xff"|plural }}',
    '{{ "person"|plural("en", false, 1) }}',
    // slug
    '{{ "Hello World"|slug }}',
    '{{ "Hello World"|slug("_", "en") }}',
    '{{ null|slug }}',
    '{{ [1]|slug }}',
    '{{ 12.5|slug }}',
    '{{ ""|slug }}',
    '{{ "a b"|u|slug }}',
    '{{ "a b"|slug.upper }}',
    '{{ "a b"|slug(null) }}',
    '{{ "a b"|slug([]) }}',
    '{{ "a b"|slug("") }}',
    '{{ "a b"|slug("<") }}',
    '{{ "a b"|slug("-", 1) }}',
    '{{ "a b"|slug("-", []) }}',
    '{{ "a b"|slug("-", "xx") }}',
    '{{ "a b"|slug(locale="en", separator="_") }}',
    '{{ "you & me @ home"|slug }}',
    '{{ "you & me @ home"|slug("-", "en") }}',
    '{{ "you & me"|slug("-", "en_GB") }}',
    '{{ "Äpfel & Öl"|slug }}',
    '{{ "Äpfel & Öl"|slug("-", "de") }}',
    '{{ "Äpfel & Öl"|slug("-", "de_AT") }}',
    '{{ "Привет мир"|slug }}',
    '{{ "Привет мир"|slug("-", "ru") }}',
    '{{ "北京 市"|slug("-", "zh") }}',
    '{{ "\xff"|slug }}',
    '{{ "a b"|slug("\xff") }}',
];

function environment(array $templates): Environment
{
    $twig = new Environment(new ArrayLoader($templates), ['cache' => false, 'strict_variables' => true]);
    $twig->addGlobal('global', 'global');
    $twig->addExtension(new StringExtension());

    return $twig;
}

foreach ($templates as $template) {
    $record = ['template' => base64_encode($template)];
    try {
        $record['output'] = base64_encode(environment(['index.twig' => $template])->load('index.twig')->render([]));
    } catch (\Throwable $e) {
        $record['error'] = error($e);
    }
    $out['templates'][] = $record;
}

// Tests/IntegrationTest.php: IntegrationTestCase over Tests/Fixtures.
function parse_templates(string $test): array
{
    $templates = [];
    preg_match_all('/--TEMPLATE(?:\((.*?)\))?--(.*?)(?=\-\-TEMPLATE|$)/s', $test, $matches, \PREG_SET_ORDER);
    foreach ($matches as $match) {
        $templates[$match[1] ?: 'index.twig'] = $match[2];
    }

    return $templates;
}

function render_case(string $relative, int $i, array $sources, string $data, string $config, ?string $expected, ?string $exception, array &$problems): array
{
    $config = array_merge(['cache' => false, 'strict_variables' => true], $config ? eval($config.';') : []);
    $templates = [];
    foreach ($sources as $name => $source) {
        $templates[$name] = $source.str_repeat(' ', $i);
    }
    $twig = new Environment(new ArrayLoader($templates), $config);
    $twig->addGlobal('global', 'global');
    $twig->addExtension(new StringExtension());
    $data = eval($data.';');
    $record = [
        'file' => $relative,
        'case' => $i,
        'templates' => array_map(fn ($name) => [base64_encode($name), base64_encode($templates[$name])], array_keys($templates)),
    ];
    try {
        $output = trim($twig->load('index.twig')->render($data), "\n ");
        $record['output'] = base64_encode($output);
        if (null === $expected || trim($expected, "\n ") !== $output) {
            $problems[] = "$relative #$i: output differs from --EXPECT--";
        }
    } catch (\Exception $e) {
        $message = sprintf('%s: %s', $e::class, $e->getMessage());
        $record['error'] = base64_encode($message);
        if (null === $exception || trim($exception) !== trim($message)) {
            $problems[] = "$relative #$i: ".$message;
        }
    }

    return $record;
}

$fixtures = '/work/upstream/twig/twig/extra/string-extra/Tests/Fixtures';
$files = glob($fixtures.'/*.test');
sort($files);
foreach ($files as $path) {
    $relative = substr($path, strlen($fixtures) + 1);
    $test = file_get_contents($path);
    if (preg_match('/--TEST--\s*(.*?)\s*(?:--CONDITION--\s*(.*))?\s*(?:--DEPRECATION--\s*(.*?))?\s*((?:--TEMPLATE(?:\(.*?\))?--(?:.*?))+)\s*(?:--DATA--\s*(.*))?\s*--EXCEPTION--\s*(.*)/sx', $test, $match)) {
        $out['fixtures'][] = render_case($relative, 0, parse_templates($match[4]), $match[5] ?: 'return []', '', null, $match[6], $problems);
        continue;
    }
    if (!preg_match('/--TEST--\s*(.*?)\s*(?:--CONDITION--\s*(.*))?\s*(?:--DEPRECATION--\s*(.*?))?\s*((?:--TEMPLATE(?:\(.*?\))?--(?:.*?))+)--DATA--.*?--EXPECT--.*/s', $test, $match)) {
        $problems[] = "$relative: not an output test";
        continue;
    }
    if ('' !== trim($match[2]) && !eval('return '.$match[2].';')) {
        $problems[] = "$relative: its --CONDITION-- is false";
        continue;
    }
    $sources = parse_templates($match[4]);
    preg_match_all('/--DATA--(.*?)(?:--CONFIG--(.*?))?--EXPECT--(.*?)(?=\-\-DATA\-\-|$)/s', $test, $outputs, \PREG_SET_ORDER);
    foreach ($outputs as $i => $case) {
        $out['fixtures'][] = render_case($relative, $i, $sources, $case[1], $case[2] ?? '', $case[3], null, $problems);
    }
}

if ($problems) {
    fwrite(\STDERR, implode("\n", $problems)."\n");
    exit(1);
}

echo json_encode($out, \JSON_UNESCAPED_SLASHES | \JSON_PRETTY_PRINT | \JSON_THROW_ON_ERROR), "\n";
}
