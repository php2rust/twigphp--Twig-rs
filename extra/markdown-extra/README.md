# php2rust-twig-markdown-extra

A port of `twig/markdown-extra` (`8a8e3c28`, as installed by symfony/demo)
and of the library behind its `html_to_markdown` filter,
`league/html-to-markdown` 5.1.1 (`0b4066ee`), for the
[php2rust-twig](../..) compiler and runtime (library name
`twig_markdown_extra`). twig/markdown-extra is copyright (c) 2019-present
Fabien Potencier ([LICENSE-markdown-extra](LICENSE-markdown-extra));
league/html-to-markdown is copyright (c) 2015 Colin O'Dell, originally by
Nick Cernis; both MIT. Unofficial, not affiliated with or endorsed by Twig, Symfony or The
PHP League.

## Backends

| PHP library | Rust | Why |
|---|---|---|
| league/commonmark (`CommonMarkConverter`, what `DefaultMarkdown` picks first) | [pulldown-cmark](https://crates.io/crates/pulldown-cmark) 0.13 with no extensions, and `ENABLE_STRIKETHROUGH` for league's `StrikethroughExtension` | CommonMark-compliant, as `CommonMarkConverter` with its default options is; comrak (AST-based, GFM-oriented) and markdown-rs (mdast) are also compliant but larger for a filter that needs only CommonMark to HTML |
| league/html-to-markdown | [php2rust-html-to-markdown](https://github.com/php2rust/thephpleague--html-to-markdown-rs) (by git rev; ported here first, moved there with its history; re-exported as `twig_markdown_extra::html_to_markdown`), on [php2rust-dom-html](https://github.com/php2rust/compatibility-tools/tree/main/crates/php2rust-dom-html) (php2rust-compatibility-tools; libxml2 2.9.14's HTML parser) | the Rust HTML-to-Markdown crates (htmd, html2md, html-to-markdown-rs, h2m) each write their own Markdown dialect; none gives league's output, which the filter's users see. The converters are ported one by one over an arena DOM, built from the tree `DOMDocument::loadHTML()` makes (php2rust-dom-html, the parser PHP runs, in place of html5ever with libxml emulated on top) |

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `MarkdownExtension`: the `markdown_to_html` filter (safe for `html` only, so it is escaped again in other contexts, such as `js`) and the `html_to_markdown` filter with its `$options` array | `MarkdownExtension.php` | IntegrationTest (both fixtures); FunctionalTest::testMarkdownToHtmlIsNotSafeInJsContext |
| `MarkdownRuntime`: common space/tab indentation removed, then the converter | `MarkdownRuntime.php` | FunctionalTest::testStripsCommonIndentation (7 cases) |
| `MarkdownInterface`, `LeagueMarkdown` (with a given converter or league's default one), `DefaultMarkdown` | `MarkdownInterface.php`, `LeagueMarkdown.php`, `DefaultMarkdown.php` | FunctionalTest::testMarkdown (4 templates × 2 converters) |
| league/commonmark's `CommonMarkConverter` (`league::CommonMarkConverter`): the default configuration, `StrikethroughExtension`, league's `UnexpectedEncodingException`; any option or other extension is refused | league/commonmark 2.10.3 (not ported; an adapter over pulldown-cmark) | 54 inputs converted by league with and without `StrikethroughExtension` (`scripts/record.sh twig-league-commonmark`, `tests/data/league_commonmark.json`): all 108 equal |
| `htmlToMarkdown()`: the defaults `hard_break`, `strip_tags`, `remove_nodes 'head style'` under the given options; one converter for each `serialize()`d options array | `MarkdownExtension.php` | 91 filter vectors recorded from PHP, all equal |
| The legacy `Twig\Extra\Markdown\html_to_markdown()` function and its deprecation (reported as `twig/intl-extra` 3.9.0, as upstream) | `Resources/functions.php` | LegacyFunctionsTest::testHtmlToMarkdown |

The PHP oracle (`scripts/record.sh twig-markdown-extra`) records the
filter vectors and the two fixtures into `tests/data/markdown_extra.json`;
league's HtmlConverterTest is recorded and run in
php2rust-html-to-markdown, whose README lists its known differences from
PHP (an iconv `<meta>` charset, e-mail links, custom environments).

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| Markdown libraries | `DefaultMarkdown` takes league/commonmark, then michelf/php-markdown, erusev/parsedown, then tempest/markdown; `MichelfMarkdown`, `ErusevMarkdown` and `TempestMarkdown` exist | `LeagueMarkdown` and `DefaultMarkdown` only, both `CommonMark` | no Rust port of the other three dialects |
| `CommonMark` HTML | league/commonmark's renderer | pulldown-cmark's | both follow the CommonMark spec; they can differ in output details the spec leaves open (none on the recorded inputs) |
| league's configuration and extensions | every option of `CommonMarkConverter` and every extension | the defaults and `StrikethroughExtension`; the rest is refused with a `LogicException` | each needs a recorded pulldown-cmark equivalent first |
| Converter cache | `static $converters`, for the request | a thread-local map, for the thread's life | as unbounded as PHP's; PHP clears it at the end of each request |
