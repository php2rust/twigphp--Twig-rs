<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# php2rs-twigphp-string-extra

A port of `twig/string-extra` (`extra/string-extra` of the twig/twig
v3.32.1 monorepo, `8e37d923`) for the [php2rs-twigphp-twig](../..)
compiler and runtime (library name `twig_string_extra`). twig/string-extra
is copyright (c) Fabien Potencier, MIT ([LICENSE](LICENSE)); the method
tables follow symfony/string v8.2.2, copyright (c) Fabien Potencier, MIT
([LICENSE-symfony-string](LICENSE-symfony-string)). Unofficial, not
affiliated with or endorsed by Twig or Symfony.

## Backends

| PHP library | Rust | Why |
|---|---|---|
| symfony/string `UnicodeString`, `CodePointString`, `ByteString`, `AsciiSlugger` and the English, French and Spanish inflectors | `symfony-string` from [php2rust/symfony--symfony-rs](https://github.com/php2rust/symfony--symfony-rs) (`crates/string`), the port of the same classes | the port of the upstream dependency, tested there against PHP (its README); the Rust string crates (unicode-segmentation, heck, convert_case, Inflector) each have their own rules, not symfony/string's |

symfony-string comes from the same git source as the other symfony crates
here, and symfony-rs takes compatibility-tools from the same git source as
this workspace, so one `Value` type and one regex engine are built.

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `StringExtension`: the `u`, `slug`, `plural` and `singular` filters, none HTML-safe (their output is escaped) | `StringExtension.php` | IntegrationTest (the 8 fixtures); 163 edge-case templates recorded from PHP (argument types, errors, escaping) |
| `createUnicodeString()`: `new UnicodeString($text ?? '')`, the `?string` parameter, the invalid UTF-8 error | `StringExtension.php` | `string.test`; edge-case templates |
| `createSlug()`: the `SluggerInterface` of `new StringExtension($slugger)` (`with_slugger()`), an `AsciiSlugger` by default; the parameter types, the invalid UTF-8 error | `StringExtension.php` | `slug.test`; edge-case templates (German, Russian and Chinese locales, symbols, separators) |
| `plural()` and `singular()`: the `en`, `es` and `fr` inflectors, `$all`, the `Locale "%s" is not supported.` error, the parameter types | `StringExtension.php` | `plural*.test`, `singular*.test`; edge-case templates |
| The string objects templates call methods on: `UnicodeString`, and the `CodePointString` and `ByteString` of `toCodePointString()` and `toByteString()`; every public method (`get_class_methods()` order, for `getAttribute()`'s lookup), each argument coerced as PHP's coercive typing mode does, the `TypeError` and `ArgumentCountError` texts with the declaring class, named arguments, string results as new objects of the class, `__toString()`, `jsonSerialize()`, `__construct()` and `__unserialize()` in place | symfony/string `UnicodeString.php`, `AbstractUnicodeString.php`, `AbstractString.php`, `CodePointString.php`, `ByteString.php` | the method tables against PHP's Reflection of the three classes (`methods_test.rs`); edge-case templates for every method |

## Differences from PHP

[docs/differences.md](../../docs/differences.md#twigstring-extra-3321) lists them, with their reasons and tests.
