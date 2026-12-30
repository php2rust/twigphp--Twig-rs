<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# php2rs-twigphp-html-extra

A port of `twig/html-extra` v3.32.0 (`1831727b`)
for the [php2rs-twigphp-twig](../..) compiler and
runtime (library name `twig_html_extra`). twig/html-extra is copyright
(c) Fabien Potencier, MIT ([LICENSE](LICENSE)). Unofficial, not
affiliated with or endorsed by Twig or Symfony.

## Backends

| PHP library | Rust | Why |
|---|---|---|
| symfony/mime `MimeTypes` (what `data_uri` guesses the MIME type with) | [symfony-mime](https://github.com/php2rust/symfony--symfony-rs) from php2rust/symfony-rs, the port of the same class | the port of the upstream dependency; its `finfo` guesser runs libmagic's rules in safe Rust (pure-magic and magic-db). The Rust crates that guess from bytes (infer, tree_magic_mini, file-format) each have their own type list and names, not libmagic's |

Everything else (`Cva`, the attribute value classes, the escaping) is
the package's own code or php2rs-twigphp-twig's escaper.

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `HtmlExtension`: the `data_uri`, `html_attr_merge` and `html_attr_type` filters, the `html_classes`, `html_cva` and `html_attr` functions; only `html_attr` is HTML-safe, so its output is escaped again in other contexts (`js`) | `HtmlExtension.php` | IntegrationTest (8 fixture cases); 113 edge-case templates recorded from PHP (argument types, errors, escaping, autoescape contexts) |
| `dataUri()`: parameters, `rawurlencode()`/base64, the MIME type guessed from the data (`new MimeTypes()` unless the extension is given one) | `HtmlExtension.php` | `data_uri.test`; edge-case templates (empty, one byte, PHP, JSON, HTML, GIF, PDF data) |
| `htmlClasses()`: strings, `Twig\Markup`, arrays of conditions, the `RuntimeError`s | `HtmlExtension.php` | `html_classes*.test`; edge-case templates |
| `Cva` and `htmlCva()`: base, variants, compound and default variants, additional classes, coercive parameter types; `apply()` callable from templates | `Cva.php`, `HtmlExtension.php` | CvaTest (9 tests); `html_cva*.test` |
| `htmlAttrMerge()`: merge rules (`MergeableInterface`, iterables, scalars and objects), the empty-string rule, the `RuntimeError`s | `HtmlExtension.php` | HtmlAttrMergeTest (2 tests, 17 cases) |
| `htmlAttr()` and `htmlAttrValue()`: `aria-*` and `data-*` rules, JSON for `data-*`, token lists and inline styles, backed enums, `AttributeValueInterface`, names escaped with `html_attr_relaxed` and values with `html` | `HtmlExtension.php` | HtmlAttrTest (5 tests, 38 + 20 cases) |
| `SeparatedTokenList`, `InlineStyle`, `AttributeValueInterface`, `MergeableInterface` | `HtmlAttr/*.php` | HtmlAttrTest, HtmlAttrMergeTest, edge-case templates |
| The legacy `twig_html_classes()` function and its deprecation | `Resources/functions.php` | LegacyFunctionsTest |

PHP objects of other classes take part through the interfaces when they
report them (`PhpObject::instance_of()`) and answer their methods
(`getValue()`, `mergeInto()`, `appendFrom()`).

## Differences from PHP

[docs/differences.md](../../docs/differences.md#twightml-extra-3320) lists them, with their reasons and tests.
