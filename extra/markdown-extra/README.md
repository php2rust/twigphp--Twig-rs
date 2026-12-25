# php2rust-twig-markdown-extra

A port of `twig/markdown-extra` v3.31.1 (`fec48a4e`)
and of the library behind its `html_to_markdown` filter,
`league/html-to-markdown` 5.2.7 (`447070ed`), for the
[php2rust-twig](../..) compiler and runtime (library name
`twig_markdown_extra`). twig/markdown-extra is copyright (c) 2019-present
Fabien Potencier ([LICENSE-markdown-extra](LICENSE-markdown-extra));
league/html-to-markdown is copyright (c) 2015 Colin O'Dell, originally by
Nick Cernis; both MIT. Unofficial, not affiliated with or endorsed by Twig, Symfony or The
PHP League.

## Backends

| PHP library | Rust | Why |
|---|---|---|
| league/commonmark (`CommonMarkConverter`, what `DefaultMarkdown` picks first) | [php2rust-league-commonmark](https://github.com/php2rust/league--commonmark-rs) (by git) | the port of the same library: its HTML, options and extensions. Until 26 December 2026 this crate used pulldown-cmark, which has no league options |
| league/html-to-markdown | [php2rust-html-to-markdown](https://github.com/php2rust/thephpleague--html-to-markdown-rs) (by git; ported here first, moved there with its history; re-exported as `twig_markdown_extra::html_to_markdown`), on [php2rust-dom-html](https://github.com/php2rust/compatibility-tools/tree/main/crates/php2rust-dom-html) (php2rust-compatibility-tools; libxml2 2.9.14's HTML parser) | the Rust HTML-to-Markdown crates (htmd, html2md, html-to-markdown-rs, h2m) each write their own Markdown dialect; none gives league's output, which the filter's users see. The converters are ported one by one over an arena DOM, built from the tree `DOMDocument::loadHTML()` makes (php2rust-dom-html, the parser PHP runs, in place of html5ever with libxml emulated on top) |

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `MarkdownExtension`: the `markdown_to_html` filter (safe for `html` only, so it is escaped again in other contexts, such as `js`) and the `html_to_markdown` filter with its `$options` array | `MarkdownExtension.php` | IntegrationTest (both fixtures); FunctionalTest::testMarkdownToHtmlIsNotSafeInJsContext |
| `MarkdownRuntime`: common space/tab indentation removed, then the converter | `MarkdownRuntime.php` | FunctionalTest::testStripsCommonIndentation (7 cases) |
| `MarkdownInterface`, `LeagueMarkdown` (with a given converter or league's default one), `DefaultMarkdown` | `MarkdownInterface.php`, `LeagueMarkdown.php`, `DefaultMarkdown.php` | FunctionalTest::testMarkdown (4 templates × 2 converters) |
| league/commonmark's `CommonMarkConverter` (`league::CommonMarkConverter`): `new($config)`, `addExtension()` with the class of a league extension, `convert()`, league's exceptions; a value that a container can hold, with league's converter made once for each thread | league--commonmark-rs's converter | 54 inputs converted by league 2.10.3 with and without `StrikethroughExtension` (`scripts/record.sh twig-league-commonmark`), all equal; an option with an extension, a wrong option |
| `htmlToMarkdown()`: the defaults `hard_break`, `strip_tags`, `remove_nodes 'head style'` under the given options; one converter for each `serialize()`d options array, at most 100 | `MarkdownExtension.php` | 91 filter vectors recorded from PHP, all equal |
| The legacy `Twig\Extra\Markdown\html_to_markdown()` function and its deprecation (3.9.0) | `Resources/functions.php` | LegacyFunctionsTest::testHtmlToMarkdown |

The PHP oracle (`scripts/record.sh twig-markdown-extra`) records the
filter vectors and the two fixtures into `tests/data/markdown_extra.json`;
league's HtmlConverterTest is recorded and run in
php2rust-html-to-markdown, whose README lists its known differences from
PHP (an iconv `<meta>` charset, e-mail links, custom environments).

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| Markdown libraries | `DefaultMarkdown` takes league/commonmark, then michelf/php-markdown, erusev/parsedown, then tempest/markdown; `MichelfMarkdown`, `ErusevMarkdown` and `TempestMarkdown` exist | `LeagueMarkdown` and `DefaultMarkdown` only, both `CommonMark` | no Rust port of the other three dialects |
| league's extensions | any object of a class that implements `ExtensionInterface` | the classes of `League\CommonMark\Extension`, but not `FrontMatterExtension`; another class is refused with a `LogicException` | an extension of the application is Rust code: give it to league--commonmark-rs's environment in an own `MarkdownInterface` |
| Converter cache | `static $converters`, for the request | a thread-local list, for the thread's life | PHP clears it at the end of each request; both keep 100 at most |
