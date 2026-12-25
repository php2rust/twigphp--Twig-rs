# php2rust-twig-inky-extra

A port of `twig/inky-extra` (`extra/inky-extra` of the twig/twig v3.32.1
monorepo, `8e37d923`) for the [php2rust-twig](../..) compiler
and runtime (library name `twig_inky_extra`). twig/inky-extra is copyright
(c) Fabien Potencier, MIT ([LICENSE](LICENSE)). Unofficial, not
affiliated with or endorsed by Twig, Inky or libxml2.

## Backend

The filter calls lorenzo/pinky 1.1.0 (`Pinky\transformString()`, then
`saveHTML()`), ported as [php2rust-pinky](https://github.com/php2rust/lorenzo--pinky-rs) (by git in the root
`Cargo.toml`, re-exported as `twig_inky_extra::pinky`), on
php2rust-compatibility-tools' php2rust-dom-html (libxml2 2.9.14's HTML
parser and serializer). pinky was ported here first and moved there with
its history; its README lists how the parser and the XSL stylesheets are
ported, and its 45 test documents and 199 edge inputs recorded from PHP.

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `InkyExtension`: the `inky_to_html` filter, HTML-safe, pre-escaping its input as HTML; a `string` parameter (scalars and `Stringable` coerced, otherwise the `TypeError`); `DOMDocument::loadHTML()`'s `ValueError` for `''` | `InkyExtension.php` | IntegrationTest (`inky.test`), FunctionalTest; 21 edge-case templates recorded from PHP (escaping strategies, `raw`, argument types, errors, extra arguments) |
| `twig_inky()`: the deprecation, then `InkyExtension::inky()` | `Resources/functions.php` | LegacyFunctionsTest |

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| Other libxml2 versions | PHP on libxml2 2.13 and later writes and repairs some markup differently | libxml2 2.9.14 (Debian bookworm, the oracle) | one version's rules; the recordings name it |
| A `Content-Type` meta charset other than UTF-8, ISO-8859-1 or US-ASCII | `saveHTML()` converts with iconv (and writes nothing for a charset iconv does not know) | a `RuntimeException` | php2rust-dom-html refuses what it cannot write as libxml does |
| `TypeError` texts | name the PHP file and line of the call | without them | compiled templates have no PHP call site; the tests compare the texts without it |
