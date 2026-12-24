# php2rust-twig-string-extra

A port of `twig/string-extra` (`extra/string-extra` of the twig/twig
v3.30.0 monorepo, `8c737079`) for the [php2rust-twig](../..)
compiler and runtime (library name `twig_string_extra`). twig/string-extra
is copyright (c) Fabien Potencier, MIT ([LICENSE](LICENSE)); the method
tables follow symfony/string v8.1.10, copyright (c) Fabien Potencier, MIT
([LICENSE-symfony-string](LICENSE-symfony-string)). Unofficial, not
affiliated with or endorsed by Twig or Symfony.

## Backends

| PHP library | Rust | Why |
|---|---|---|
| symfony/string `UnicodeString`, `CodePointString`, `ByteString` and the English, French and Spanish inflectors | `symfony-string` from [php2rust/symfony--symfony-rs](https://github.com/php2rust/symfony--symfony-rs) (`crates/string`), the port of the same classes | the port of the upstream dependency, tested there against PHP (its README); the Rust string crates (unicode-segmentation, heck, convert_case, Inflector) each have their own rules, not symfony/string's |

symfony-string comes from the same git source as the other symfony crates
here, and symfony-rs takes compatibility-tools from the same git source as
this workspace, so one `Value` type and one regex engine are built.

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `StringExtension`: the `u`, `plural` and `singular` filters, none HTML-safe (their output is escaped) | `StringExtension.php` | IntegrationTest (the 8 fixtures; `slug.test` is a known difference); 137 edge-case templates recorded from PHP (argument types, errors, escaping) |
| `createUnicodeString()`: `new UnicodeString($text ?? '')`, the `?string` parameter, the invalid UTF-8 error | `StringExtension.php` | `string.test`; edge-case templates |
| `plural()` and `singular()`: the `en`, `es` and `fr` inflectors, `$all`, the `Locale "%s" is not supported.` error, the parameter types | `StringExtension.php` | `plural*.test`, `singular*.test`; edge-case templates |
| The string objects templates call methods on: `UnicodeString`, and the `CodePointString` and `ByteString` of `toCodePointString()` and `toByteString()`; every public method (`get_class_methods()` order, for `getAttribute()`'s lookup), each argument coerced as PHP's coercive typing mode does, the `TypeError` and `ArgumentCountError` texts with the declaring class, named arguments, string results as new objects of the class, `__toString()`, `jsonSerialize()`, `__construct()` and `__unserialize()` in place | symfony/string `UnicodeString.php`, `AbstractUnicodeString.php`, `AbstractString.php`, `CodePointString.php`, `ByteString.php` | the method tables against PHP's Reflection of the three classes (`methods_test.rs`); edge-case templates for every method |

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| The `slug` filter | `AsciiSlugger::slug()` (ICU transliterators) | throws a `Twig\Error\RuntimeError` | symfony-string has no transliterator; the follow-up is an AsciiSlugger on ICU4X (PLAN.md). `slug.test` and two recorded templates differ |
| `localeLower()`, `localeUpper()`, `localeTitle()` | ICU locale case mappings | throw a `LogicException` | symfony-string has no locale-dependent case mapping; three recorded templates differ |
| `toByteString()` to an encoding mbstring and iconv do not know | `''`, with iconv's warning | throws a `LogicException` | symfony-string converts to UTF-8, Windows-1252 and windows-1250 only (its README); one recorded template differs |
| `replaceMatches()` with a callable `$to` | calls it for each match | throws a `LogicException` | the object has no way to call a template's arrow function |
| `TypeError` and `ArgumentCountError` texts | name the PHP file and line of the call (`, called in <file> on line <n>`) | without them | compiled templates have no PHP call site; the tests compare the texts without it |
| Deprecations and warnings PHP prints (a float with a fraction for an `int` parameter, `Array to string conversion`) | printed | not printed | the engine's notices have no counterpart in php2rust-twig |
| The string objects as arrays | `(array)` and `get_object_vars()` see their protected properties | no properties | they are Rust objects; `==` and `<` between two of them compare their strings, as PHP's property comparison does |
| `new StringExtension($slugger)` | takes a `SluggerInterface` | takes nothing | there is no slugger to pass |
