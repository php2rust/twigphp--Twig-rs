<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# php2rs-twigphp-cssinliner-extra

A port of `twig/cssinliner-extra` (`extra/cssinliner-extra` of the
twig/twig v3.32.1 monorepo, `8e37d923`) for the [php2rs-twigphp-twig](../..)
compiler and runtime (library name `twig_cssinliner_extra`).
twig/cssinliner-extra is copyright (c) Fabien Potencier, MIT
([LICENSE](LICENSE)). Unofficial, not affiliated with or endorsed by Twig.

```twig
{% apply inline_css(source('email.css')) %}<p>Hello</p>{% endapply %}
```

## Backend

The filter calls `TijsVerkoyen\CssToInlineStyles\CssToInlineStyles`,
ported as php2rs-tijsverkoyen-css-to-inline-styles in
[php2rust/tijsverkoyen--CssToInlineStyles-rs](https://github.com/php2rust/tijsverkoyen--CssToInlineStyles-rs)
(by git in the root `Cargo.toml`), which loads and saves the HTML with
php2rs-compatibility-tools' `php2rs_compatibility_tools::dom_html`, as inky-extra and
markdown-extra do.

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `CssInlinerExtension`: the `inline_css` filter, HTML-safe, pre-escaping its input as HTML; `inlineCss(string $body, string ...$css)` (scalars and `Stringable` coerced, otherwise the `TypeError`, which names a variadic argument by number), the style sheets joined by newlines, one inliner for the process | `CssInlinerExtension.php` | IntegrationTest (`inline_css.test`), FunctionalTest; 36 edge-case templates recorded from PHP 8.4.27 (escaping strategies, `raw`, several style sheets, argument types, errors, CSS bytes that are not UTF-8) |
| `twig_inline_css()`: the deprecation, then `CssInlinerExtension::inlineCss()` | `Resources/functions.php` | LegacyFunctionsTest |

`tests/data/cssinliner_extra.json` is recorded by
`oracle/recorders/twig_cssinliner_extra.php`
(`scripts/record.sh twig-cssinliner-extra`).

## Differences from PHP

None known: CSS bytes that are not UTF-8 reaching a `style` attribute
are written as they are, as in PHP (`php2rs_compatibility_tools::dom_html` keeps attribute
values as bytes).
