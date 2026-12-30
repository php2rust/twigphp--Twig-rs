<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# php2rs-twigphp-inky-extra

A port of `twig/inky-extra` (`extra/inky-extra` of the twig/twig v3.32.1
monorepo, `8e37d923`) for the [php2rs-twigphp-twig](../..) compiler
and runtime (library name `twig_inky_extra`). twig/inky-extra is copyright
(c) Fabien Potencier, MIT ([LICENSE](LICENSE)). Unofficial, not
affiliated with or endorsed by Twig, Inky or libxml2.

## Backend

The filter calls lorenzo/pinky 1.1.0 (`Pinky\transformString()`, then
`saveHTML()`), ported as [php2rs-lorenzo-pinky](https://github.com/php2rust/lorenzo--pinky-rs) (by git in the root
`Cargo.toml`, re-exported as `twig_inky_extra::pinky`), on
php2rs-compatibility-tools' `php2rs_compatibility_tools::dom_html` (libxml2 2.9.14's HTML
parser and serializer). pinky was ported here first and moved there with
its history; its README lists how the parser and the XSL stylesheets are
ported, and its 45 test documents and 199 edge inputs recorded from PHP.

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `InkyExtension`: the `inky_to_html` filter, HTML-safe, pre-escaping its input as HTML; a `string` parameter (scalars and `Stringable` coerced, otherwise the `TypeError`); `DOMDocument::loadHTML()`'s `ValueError` for `''` | `InkyExtension.php` | IntegrationTest (`inky.test`), FunctionalTest; 21 edge-case templates recorded from PHP (escaping strategies, `raw`, argument types, errors, extra arguments) |
| `twig_inky()`: the deprecation, then `InkyExtension::inky()` | `Resources/functions.php` | LegacyFunctionsTest |

## Differences from PHP

[docs/differences.md](../../docs/differences.md#twiginky-extra-3321) lists them, with their reasons and tests.
