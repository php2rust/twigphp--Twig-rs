# Differences from PHP

This is the complete list of the known differences between the crates of this repository and
the packages that they port. Each one has its reason, and the test that fixes the behaviour of
the port. "Types" in the last column means that the compiler enforces it. "None" means that no
test covers the difference. A decision number (`T031`) refers to
[DECISIONS.md](../DECISIONS.md).

`twig/cache-extra`, `twig/clock-extra` and `twig/cssinliner-extra` have no known differences.

Review: the list was made from the crate READMEs and `AUDIT.md` on 2026-12-26. Approved by
the owner on 2026-12-26.

## twig/twig 3.32.1

Crate: `php2rs-twigphp-twig`.

| No. | Area | In PHP | In this port | Reason | Test |
|---|---|---|---|---|---|
| 1 | `template_from_string()` (StringLoaderExtension) | Compiles any string at run time | A string literal passed to it, or set to a variable with `{% set %}` in the same template and then passed, is compiled at build time (`compile_set()`); any other string gives a runtime error | Decision T035 (`DECISIONS.md`): templates are compiled to Rust ahead of time; a second engine (an interpreter) would duplicate the compiler | `string_loader_extension_test.rs` |
| 2 | `Twig\Environment` built by a container (`twig::object`) | The extensions are initialized at the first filter, function, tag or template lookup; until then `addExtension()` works | The environment is built at the first call that needs it (`render()`, `getExtension()`, `getGlobals()`...), with the extensions added so far; a later `addExtension()` is the `LogicException` PHP throws once they are initialized. The `cache` and `auto_reload` options are ignored, a callable `autoescape` option, a `DateTimeZone` given to `setTimezone()` and an undefined-callable callback that returns a Twig callable (rather than `false` or throwing) are refused | `Environment` takes its extensions when it is made; templates are compiled ahead of time (T031); the refused values are PHP objects the port cannot turn into Rust ones | `object_test.rs` |
| 3 | `dump()` (DebugExtension) | `var_dump()` of any value | Objects are refused (a logic error) | `php2rs_compatibility_tools::value`'s `var_dump()` has no object handles (`#3`) or property visibility | None |
| 4 | `convert_encoding` | glibc's `iconv()`, any charset | UTF-8, UTF-16/32, UCS-2, ASCII, Latin-1, Latin-9, Windows-1252, ISO-2022-JP (php2rs-ext-iconv); other charsets are a logic error | Only these charsets are checked against glibc's answers; decision T036 | `ext/iconv/tests/iconv.rs` |
| 5 | `createTemplate()` | Compiles any string at run time | Loads a string compiled at build time (`compile_set_with()`); any other string gives a runtime error | As `template_from_string()` (T035) | `legacy_sandbox_test.rs` |
| 6 | Callable strings (`sort("strnatcasecmp")` and the other arrow filters, deprecated since Twig 3.15) | Any PHP function | `strnatcmp`, `strnatcasecmp`, `strtoupper`, `strtolower`, `trim`, `intval`, `is_string`, `is_int`; others are not callable | There is no PHP function table; `php2rs_compatibility_tools::value` could hold one later | None |
| 7 | `constant` and PHP's own constants | Every constant of the running PHP is known; reading `E_STRICT` triggers PHP's deprecation | Those in `tests/data/constants.json` are known, with PHP 8.4.27's values (`PHP_EOL` is the platform's); another one, `E_STRICT` included, is undefined unless the application adds it to `CoreOptions::constants` | The table of PHP's constants is recorded from one PHP; a warning has no counterpart | `constants_test.rs` |
| 8 | Sandbox string coercion of custom callables | `CallableParameters::isStringCoercionSafe()` reflects each parameter's type | A custom callable's parameter is unsafe (its `__toString()` is checked) unless declared `Parameter::coercion_safe()`; the core, debug and string loader callables match PHP (`tests/callable_parameters.rs`) | No PHP reflection; the conservative default can refuse a `__toString()` PHP would skip, never the reverse | `callable_parameters.rs` |
| 9 | Charset | Any charset `mbstring`/`iconv` handle (escaper, `length`, `slice`, `random`, `reverse`, `shuffle`) | The escaper, `random`, `reverse` and `shuffle` convert a string through UTF-8 as upstream does, with php2rs-ext-iconv's charsets (as `convert_encoding`); the `html` strategy keeps an invalid sequence of a multibyte charset (Big5, EUC-JP...), which PHP substitutes; `length` and `slice` read UTF-8 | Decision T036: an encoding crate is added when an application needs another charset for `mbstring` | `escaper_runtime_test.rs`, in part |
| 10 | File-extension escaping (`FileExtensionEscapingStrategy::guess()`) | `pathinfo()` follows the host: on Windows `\` also separates directories | Linux basename rules on every platform: only `/` separates directories, so on Windows `foo\bar.js` is read as one name | Decision T018: template names are logical names, and a template must compile to the same strategy wherever it is built | `file_extension_escaping_strategy_test.rs` |
| 11 | `AttributeExtension` | Reflects the class's methods and attributes at run time; a `LogicException` comes at the first lookup of a callable | Reads the metadata the converter wrote from the PHP attributes; the `LogicException` comes when the `Environment` is made; no `getLastModified()` | Decision T032: Rust has no reflection over methods, and the metadata is static in the PHP source | `attribute_extension_test.rs` |
| 12 | Loaders and cache | A loader's template is compiled when first loaded, into a cache of PHP classes | The loaders resolve names with PHP's rules at run time, but the templates they find must have been compiled by a build step (`CompiledLoader`); a source that was not compiled is a `LoaderError` (`Template "X" was not compiled: its source is not the one the build read.`). A `TemplateWrapper` reloads its template by name, so after the loader resolves the name to another file an old wrapper renders the new template. No runtime cache. `phar://` paths are not directories | Decision T031: templates are compiled to Rust ahead of time; the PHP class cache does not apply | `filesystem_loader_test.rs`, in part |
| 13 | Output | `display()`, `stream()`, `flush` and yield-based streaming | Render collects the output into one buffer; `flush` emits nothing | Decision T019: a streaming API is added if the HTTP layer needs one | None |
| 14 | Extensibility | PHP subclasses of nodes and parsers, reflection helpers, `#[AsTwig*]` discovery, `twig_*` legacy functions | Typed Rust registrations; closed node and parser types | Decisions T037 and T032: discovery metadata is generated at conversion time | Types |
| 15 | Interleaved renders | Two streams (generators, fibers) can alternate | A render runs to its end | Decision T019; the four upstream tests of this are `n/a` | None (four upstream tests are `n/a`) |
| 16 | Profile memory (`Profile::getMemoryUsage()`, `getPeakMemoryUsage()`) | `memory_get_usage()` and `memory_get_peak_usage()` at enter and leave | Always 0 (the dumpers print `0` for Blackfire's `mu` and `pmu`) | Rust's allocator keeps no such counters | None |
| 17 | `Profile::unserialize()` of a child that is not a profile | The child (a `__PHP_Incomplete_Class`) stays in `getProfiles()` | The child is left out | A profile's children are `Profile`s in Rust | None |
| 18 | PHP references in arrays | An array can hold a reference to itself (`$a[] = &$a`); the sandbox's string checks skip a reference they have seen | Arrays are values with no references, so no array contains itself; the checks track object cycles (`\Traversable`s) as PHP does | `php2rs_compatibility_tools::value` has no reference type (T004) | Types |
| 19 | A `whitespace_line_chars` class that does not compile | Each `preg_match()` with a closing-tag pattern raises the warning `preg_match(): Compilation failed: ... at offset N` and matches nothing | The closing-tag patterns match nothing, with no warning | The PCRE2 message and its offset in upstream's whole pattern are not available; the class is compiled on its own (T041) | `findings_test.rs` (`T041`) |
| 20 | A `whitespace_line_chars` text with a `]` after its first character | The `]` ends the class and the rest becomes part of upstream's pattern | The whole text is one class (`[<text>]` compiled on its own, which fails or differs) | The class is a set of bytes kept per lexer (T041) | None |
| 21 | `addFilter()`, `addFunction()`, `addTest()`, `addTokenParser()`, `addNodeVisitor()` (StagingExtension) | The callable or object is added to the environment until its extensions are initialized | `Environment::add_filter()` and the other `add_*` methods take `&mut self`, so they come before the environment is shared; a callable must name the Rust function compiled templates call (`TwigCallable::rust()`), and a node visitor is given as a function that makes one for each parse. The errors are PHP's (`tests/staging_extension_test.rs`, 19 recorded cases) | Templates are compiled to Rust ahead of time; a node visitor keeps its state per parse (see `Extension::node_visitors()`) | `staging_extension_test.rs` |
| 22 | An invalid `optimizations` mode | Any first use of the extensions (`tokenize()`, `getFilter()`, a parse) throws `InvalidArgumentException` | The first parse fails with it; `tokenize()` and the callable getters do not check the mode | `Extension::node_visitors()` cannot fail, so the optimizer's visitor carries the error (T016) | None |
| 23 | The `filter` filter's iterator | `CallbackFilterIterator` can be traversed anywhere, and its callback also gets the inner iterator | Traversed only by the environment that renders it (elsewhere `traverse()` gives a `LogicException`); the arrow gets the value and the key | a Twig arrow function is called through its environment | None |
| 24 | Objects without `PhpObject::iterator()` | An `Iterator` is read one call at a time | An object that only implements `PhpObject::traverse()` gives all its items at once | such objects have no lazy iterator to call | None |

## twig/html-extra 3.32.0

Crate: `php2rs-twigphp-html-extra`.

| No. | Area | In PHP | In this port | Reason | Test |
|---|---|---|---|---|---|
| 25 | MIME types guessed by `data_uri` | libmagic in PHP's `fileinfo` extension | symfony-mime's `finfo` guesser (pure-magic with magic-db's rules) | the owner's choice for symfony-mime (its PLAN.md decision 18); its README lists the types that differ. One recorded template differs: the bytes `\x00\x01\x02\x03\xff\xfe` are `image/g3fax` here, `application/octet-stream` in PHP | `integration_test.rs` (`KNOWN_DIFFERENCES`) |
| 26 | `TypeError` and `ArgumentCountError` texts | name the PHP file and line of the call (`, called in <file> on line <n>`) | without them | compiled templates have no PHP call site; the tests compare the texts without it | `integration_test.rs` (texts without the call) |
| 27 | `null` as a `data_uri` parameter value | `''`, with PHP's `rawurlencode(): Passing null ...` deprecation notice | `''`, no notice | the engine's notice has no counterpart in php2rs-twigphp-twig | None |
| 28 | `Cva` and the attribute value objects as arrays | `(array)` and `get_object_vars()` see their private properties | no properties | they are Rust objects; `json_encode()` (`data-*`) gives `{}` for them in both | None |

## twig/inky-extra 3.32.1

Crate: `php2rs-twigphp-inky-extra`.

| No. | Area | In PHP | In this port | Reason | Test |
|---|---|---|---|---|---|
| 29 | Other libxml2 versions | PHP on libxml2 2.13 and later writes and repairs some markup differently | libxml2 2.9.14 (Debian bookworm, the oracle) | one version's rules; the recordings name it | None |
| 30 | A `Content-Type` meta charset other than UTF-8, ISO-8859-1 or US-ASCII | `saveHTML()` converts with iconv (and writes nothing for a charset iconv does not know) | a `RuntimeException` | `php2rs_compatibility_tools::dom_html` refuses what it cannot write as libxml does | None |
| 31 | `TypeError` texts | name the PHP file and line of the call | without them | compiled templates have no PHP call site; the tests compare the texts without it | `integration_test.rs` (texts without the call) |

## twig/intl-extra 3.32.0

Crate: `php2rs-twigphp-intl-extra`.

| No. | Area | In PHP | In this port | Reason | Test |
|---|---|---|---|---|---|
| 32 | The `*_names` functions with `en_US_POSIX` | the names in ICU's POSIX order | a `RuntimeError` saying so | php-intl's `Collator` does not provide the POSIX collation ([symfony-intl's README](https://github.com/php2rust/symfony--symfony-rs/blob/main/src/Symfony/Component/Intl/README.md)); 1 template is refused | `integration_test.rs` (refused) |
| 33 | The `scientific`, `spellout`, `ordinal` and `duration` styles (`format_scientific_number`, `format_spellout_number`, ...) | ICU's scientific notation and rule-based formats | a `RuntimeError` saying so | ext/intl's `NumberFormatter` writes the decimal, percent and currency styles only ([its README](../ext/intl/README.md)); `format_number.test` (a spellout line), 2 templates, the spellout call of `testFormatterOverridenProto` and 1 edge-case prototype render are refused | `integration_test.rs` (refused) |
| 34 | The `relative_*` date formats | ICU's "today", "yesterday" | refused (`RuntimeError`) | ext/intl does not have ICU's relative day names yet; `format_date_php8_ICU72.test` is refused | `integration_test.rs` (refused) |
| 35 | What ext/intl refuses (some low-data locales, generic zone names `v`, non-Gregorian `traditional` calendars, dates before 1582) | formatted | a `RuntimeError` saying so | [ext/intl's README](../ext/intl/README.md) | `integration_test.rs` (refused) |
| 36 | Non-Gregorian calendars from a prototype: a `TRADITIONAL` prototype of a locale whose calendar is not the Gregorian one (`th_TH`, `ja_JP@calendar=japanese`), an `IntlCalendar` of another calendar (`en_US@calendar=hebrew`), the `@calendar=gregorian` pattern `derivedPrototypePattern()` asks for such a locale | formatted | the prototype is refused (`Error::Unsupported` from ext/intl), or a `RuntimeError` saying so | as the row above; in `testFormatterCalendarPrecedence` 3 prototypes and the `traditional` call on `th_TH`, in `testFormatterProtoPatternDoesNotOverrideAnExplicitLocale` the `ja_JP` prototype, and 2 edge-case renders are refused | `intl_extension_test.rs` (refused) |
| 37 | `GMT+03:00` as `$timezone` | a `DateTimeZone` | `php2rs_compatibility_tools::date`'s "Unknown or bad timezone" | `php2rs_compatibility_tools::date` does not parse `GMT+hh:mm` names; one recorded template differs | `integration_test.rs` (`KNOWN_DIFFERENCES`) |
| 38 | `TypeError` texts | name the PHP file and line of the call | without them | compiled templates have no PHP call site | `integration_test.rs` (texts without the call) |

## twig/markdown-extra 3.31.1

Crate: `php2rs-twigphp-markdown-extra`.

| No. | Area | In PHP | In this port | Reason | Test |
|---|---|---|---|---|---|
| 39 | Markdown libraries | `DefaultMarkdown` takes league/commonmark, then michelf/php-markdown, erusev/parsedown, then tempest/markdown; `MichelfMarkdown`, `ErusevMarkdown` and `TempestMarkdown` exist | `LeagueMarkdown` and `DefaultMarkdown` only, both `CommonMark` | no Rust port of the other three dialects | Types |
| 40 | league's extensions | any object of a class that implements `ExtensionInterface` | the classes of `League\CommonMark\Extension`, but not `FrontMatterExtension`; another class is refused with a `LogicException` | an extension of the application is Rust code: give it to league--commonmark-rs's environment in an own `MarkdownInterface` | None |
| 41 | Converter cache | `static $converters`, for the request | a thread-local list, for the thread's life | PHP clears it at the end of each request; both keep 100 at most | None |

## twig/string-extra 3.32.1

Crate: `php2rs-twigphp-string-extra`.

| No. | Area | In PHP | In this port | Reason | Test |
|---|---|---|---|---|---|
| 42 | `toByteString()` to an encoding mbstring and iconv do not know | `''`, with iconv's warning | throws a `LogicException` | symfony-string converts to UTF-8, Windows-1252 and windows-1250 only (its README); one recorded template differs | `integration_test.rs` (`KNOWN_DIFFERENCES`) |
| 43 | A pattern with a named group (`(?<name>...)`) in `match()`, `replaceMatches()` and the other methods that take a pattern | The groups are in the result by name and by number | Throws a `LogicException` | symfony-string refuses named groups | `integration_test.rs` (`KNOWN_DIFFERENCES`) |
| 44 | `replaceMatches()` with a callable that is not a `\Closure` (a function name, `[object, method]`) | Calls it for each match | Throws a `LogicException`; an arrow function and every other `\Closure` work | There is no table of PHP functions | None |
| 45 | `TypeError` and `ArgumentCountError` texts | name the PHP file and line of the call (`, called in <file> on line <n>`) | without them | compiled templates have no PHP call site; the tests compare the texts without it | `integration_test.rs` (texts without the call) |
| 46 | Deprecations and warnings PHP prints (a float with a fraction for an `int` parameter, `Array to string conversion`) | printed | not printed | the engine's notices have no counterpart in php2rs-twigphp-twig | None |
| 47 | The string objects as arrays | `(array)` and `get_object_vars()` see their protected properties | no properties | they are Rust objects; `==` and `<` between two of them compare their strings, as PHP's property comparison does | None |

## twig/extra-bundle 3.32.0

Crate: `php2rs-twigphp-twig-extra-bundle`.

| No. | Area | In PHP | In this port | Reason | Test |
|---|---|---|---|---|---|
| 48 | `Resources/config/*.php` | PHP files that the loader includes; the container tracks the files | Rust functions registered under the same paths; the container tracks the absence of the files (`FileExistenceResource`) | This repository has no PHP source files | `recorded.rs` |
| 49 | `class_exists()`: is an extra package or league/commonmark installed? | Asks the autoloader | Asks the class registry of the container: the application registers the extension classes that it uses, and `CommonMarkConverter` | Rust has no autoloader | `recorded.rs` |

## PHP extensions: iconv and intl

Crate: `php2rs-ext-iconv` and `php2rs-ext-intl`.

| No. | Area | In PHP | In this port | Reason | Test |
|---|---|---|---|---|---|
| 50 | Charsets of `iconv()` | Every charset of glibc, `//TRANSLIT` and `//IGNORE` | UTF-8, UTF-16, UTF-32, UCS-2, ASCII, Latin-1, Latin-9, Windows-1252 and ISO-2022-JP. The others are refused | Only these are compared with the answers of glibc | `ext/iconv/tests/iconv.rs` |
| 51 | Locales of `IntlDateFormatter` | All 906 locales of ICU | 113 locales (such as `ff`, `haw`, `mt`, `yi`) and the locales under them are refused | ICU4X 2.3 does not have the same names, day periods or digits as ICU 78.3 for them | `ext/intl/tests/date.rs` |
| 52 | Pattern fields `v`, `vvvv`, `VVVV` | Generic names of time zones | Refused with an error, never formatted differently | ICU4X uses other names (`UK Time` for `United Kingdom Time`) | `ext/intl/tests/date.rs` |
| 53 | Calendars that are not Gregorian, and dates before 1582-10-15 or after the year 9999 | Formatted | Refused with an error, never formatted differently | Only the Gregorian patterns are recorded; ICU uses the Julian calendar before 1582 | `ext/intl/tests/date.rs` |
| 54 | `setPattern()`, `setTimeZone()`, `parse()`, `parseCurrency()`, calendar arithmetic | Work | Not written | The filters of `twig/intl-extra` do not call them | Types |
| 55 | `NumberFormatter` styles other than decimal, percent, currency and a pattern; locale keywords; unusual rounding increments and padding positions | Formatted | Refused with an error, never formatted differently | They need data or rules that are not recorded | `ext/intl/tests/number.rs` |
