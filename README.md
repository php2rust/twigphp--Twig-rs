# php2rust-twig

<a href="https://www.php2rust.io/"><img src="php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://www.php2rust.io/) · [All projects](https://github.com/php2rust)

## Purpose

The main purpose of php2rust is to support the migration of applications
built on PHP's Symfony framework to Rust. The long-term goal is to replace
all non-Rust code in those applications while preserving application behavior.

Dependencies are ported as separate projects to keep the code modular,
reduce complexity, and make each component easier to develop and maintain.

**These ports are migration components, not drop-in replacements for PHP
packages.** They provide building blocks for converting applications to Rust;
they are not intended to be installed in an existing PHP application as
package substitutes. Supported behavior is limited to each project's
documented scope.

An unofficial Rust port of [Twig](https://github.com/twigphp/Twig) 3.32.1,
behaviour for behaviour: the same output, messages, errors and deprecations
as the PHP library. Templates are compiled to Rust ahead of time, in a
build script (`twig::compiler::compile_set()`), and run with the crate's
runtime. The upstream PHPUnit tests and integration fixtures are ported
with the same names, and vectors recorded from real PHP 8.4.27 and
twig/twig pin what the tests leave open. Not affiliated with or endorsed by
the Twig Team or Symfony.

Part of the php2rust project. The crates came from
[symfony--symfony-rs](https://github.com/php2rust/symfony--symfony-rs), with their git
history. PHP's own behaviour (values, arrays, dates, regex) comes
from [php2rust/compatibility-tools](https://github.com/php2rust/compatibility-tools);
the PHP extensions only this repository uses are in `ext/`.

The layout follows twig/twig's repository: the core package at the root,
the extra packages under `extra/`, each its own crate as upstream's are
their own Composer packages.

| Path | Crate | What it is |
|---|---|---|
| `src/`, `tests/` | php2rust-twig | twig/twig: lexer, parser, node visitors, the Rust compiler, the runtime, the sandbox (library name `twig`); [contract below](#core-twigtwig) |
| [`tests/integration/`](tests/integration) | php2rust-twig-integration | Test crate: upstream's integration fixtures and sandbox tests (`tests/IntegrationTest.php`, `tests/Fixtures/`), compiled by its build script |
| [`extra/cache-extra/`](extra/cache-extra) | php2rust-twig-cache-extra | twig/cache-extra: the `cache` tag, over symfony-rs's symfony-cache |
| [`extra/clock-extra/`](extra/clock-extra) | php2rust-twig-clock-extra | twig/clock-extra: the `now` and `today` functions, over a PSR-20 clock |
| [`extra/cssinliner-extra/`](extra/cssinliner-extra) | php2rust-twig-cssinliner-extra | twig/cssinliner-extra: the `inline_css` filter, over php2rust/tijsverkoyen--CssToInlineStyles-rs |
| [`extra/html-extra/`](extra/html-extra) | php2rust-twig-html-extra | twig/html-extra |
| [`extra/inky-extra/`](extra/inky-extra) | php2rust-twig-inky-extra | twig/inky-extra, with lorenzo/pinky ([php2rust-pinky](https://github.com/php2rust/lorenzo--pinky-rs), by git) |
| [`extra/intl-extra/`](extra/intl-extra) | php2rust-twig-intl-extra | twig/intl-extra (the date, number and name filters; README) |
| [`extra/markdown-extra/`](extra/markdown-extra) | php2rust-twig-markdown-extra | twig/markdown-extra, with league/commonmark ([php2rust-league-commonmark](https://github.com/php2rust/league--commonmark-rs), by git) and league/html-to-markdown ([php2rust-html-to-markdown](https://github.com/php2rust/thephpleague--html-to-markdown-rs), by git) |
| [`extra/string-extra/`](extra/string-extra) | php2rust-twig-string-extra | twig/string-extra |
| [`extra/twig-extra-bundle/`](extra/twig-extra-bundle) | php2rust-twig-extra-bundle | twig/extra-bundle: the Symfony bundle (its extension, configuration and compiler passes), the extra packages' catalog and the missing-extension suggestor |
| [`ext/iconv/`](ext/iconv) | php2rust-iconv | PHP's `iconv()` as glibc converts, for a set of charsets; used by the core's `convert_encoding` |
| [`ext/intl/`](ext/intl) | php2rust-ext-intl | PHP's `IntlDateFormatter` on ICU4X (CLDR 48, ICU 78.3's), for intl-extra |

**Status.** Work in progress: see the [contract table](#core-twigtwig), the
list of known differences from PHP, and the test manifest `parity/twig/twig.tsv`
(`ported`, `n/a` or `pending` for every upstream test). Not published to
crates.io (`publish = false`); use a git dependency on the `main`
branch, as all php2rust repositories do; your `Cargo.lock` records the
commit:

```toml
[dependencies]
php2rust-twig = { git = "https://github.com/php2rust/twigphp--Twig-rs", branch = "main" }
```

The library is named `twig`, as the compiled templates call it
(`::twig::runtime::...`). Its `trigger_deprecation()` comes from
`php2rust-symfony-deprecation-contracts` in
[php2rust/symfony--symfony-rs](https://github.com/php2rust/symfony--symfony-rs). A
workspace that uses Twig takes that crate from the same git source, so
that one deprecation handler sees all deprecations.

To change php2rust/compatibility-tools and see the result here at once,
add an uncommitted `.cargo/config.toml`:

```toml
[patch."https://github.com/php2rust/compatibility-tools"]
php2rust-value = { path = "../compatibility-tools/crates/php2rust-value" }
```

When the change is merged there, run `cargo update php2rust-value` here.

## Twig extras

The small Twig extra packages (`twig/intl-extra`, `twig/string-extra`,
`twig/markdown-extra`, `twig/html-extra`, `twig/clock-extra`,
`twig/cssinliner-extra` and the others) live under Twig's upstream `extra/` directory and go into this
repository's `extra/` as crates named from the PHP package: `php2rust-twig-markdown-extra`,
`php2rust-twig-html-extra`, `php2rust-twig-string-extra`,
`php2rust-twig-inky-extra`, `php2rust-twig-cache-extra`,
`php2rust-twig-clock-extra` and
`php2rust-twig-cssinliner-extra` are ported, `php2rust-twig-intl-extra` and
`php2rust-twig-extra-bundle` (`extra/twig-extra-bundle`, as upstream lays
it out) in part
(each crate's README lists its contract and known differences);
`parity/packages.tsv` lists the others.

## Checks

There is no hosted CI. Run every gate locally, from any directory:

```sh
python scripts/port_check.py
```

It runs `cargo +nightly fmt --check` (rustfmt.toml has nightly-only
options), `cargo clippy --workspace --all-targets -- -D warnings` (the
workspace has no optional features, so this covers `--all-features`),
`cargo test --workspace --all-features`, the script tests and the
sources, parity and classes checks. It reuses `dev_check.py full`, which
runs the same with the pinned toolchain's `cargo fmt`. Every check runs
even after a failure; the failures are listed at the end.

or one at a time:

```sh
cargo +nightly fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-features
bash scripts/sources.sh --check      # parity/sources.tsv from `//! Upstream:` lines
bash scripts/parity-check.sh         # parity/twig/twig.tsv against the tests
python scripts/classes.py check      # parity/classes/ against parity/sources.tsv
```

Build scripts and tests must also pass on Windows, where the main thread
has a 1 MB stack: to check on Linux, run the build and tests under
`ulimit -s 1024`.

## Upstream and vectors

`scripts/fetch-upstream.sh` checks out twig/twig and
symfony/deprecation-contracts at the pinned commits
(`parity/packages.tsv`, `upstream.tsv`) into `upstream/` (ignored by Git, read only).
`scripts/record.sh twig-lexer|twig-parser|twig-integration|twig-callable-parameters|twig-constants|all`
runs the recorders in `oracle/recorders/` in the PHP 8.4.27 image
(`oracle/`, Docker) and writes the packages' `tests/data/`. Without the
image, `docker run --rm -v "$PWD:/work:ro" -w /work php:8.4.27-cli-bookworm
php -d display_errors=stderr oracle/recorders/<recorder>.php` gives the
same vectors.

## Core: twig/twig

The root crate, php2rust-twig, is a port of `twig/twig` v3.32.1
(`8e37d923`): a build-time Twig compiler and
its runtime (library name `twig`). The contract below describes intended
coverage; consult `AUDIT.md` for observed gaps and unverified behavior.

Templates are bytes, as in PHP.

| Contract | Source | Evidence |
|---|---|---|
| `Source`: code, name, path; `getColumn()` | `Source.php` | unit test; LexerTest column cases |
| `Error` with kinds `Error`, `SyntaxError`, `LoaderError`, `RuntimeError`: message rebuilt from raw message, ` in "<name>"`, ` at line N`, ` column C`, final `.`/`?` moved to the end; `appendMessage()`, `addSuggestions()` | `Error/*.php` | unit tests; LexerTest messages |
| `Token`: types, `test()` (with the 3.21 punctuation-to-operator rule and its deprecation), `typeToString()`, `typeToEnglish()`, offsets, documentation | `Token.php` | unit tests; LexerTest |
| `TokenStream`: `next()`, `nextIf()`, `expect()` (message text), `look()`, `injectTokens()`, `test()`, `isEOF()` | `TokenStream.php` | LexerTest |
| `Lexer` with the core operators and custom tag options: text, `{{ }}`, `{% %}`, comments, documentation comments, `-` and `~` whitespace control, `verbatim`, `line`, names, numbers, strings with escapes and their deprecations, interpolation, inline comments, brackets, located `SyntaxError`s | `Lexer.php` | LexerTest (41 of 41); 781 templates (all upstream fixture templates and edge cases) tokenized by real Twig, replayed token by token |
| Nodes: the `Node` handle (shared like PHP objects, `deep_clone()` is `clone`), `Nodes`, `EmptyNode`, documentation, `__toString()`; the constructors of the expression and statement node classes with their checks and rewrites (`TrueTest` wraps, `??`, `?:`, destructuring, `matches` regex check, `set` capture optimizations, macro arguments) | `Node/**/*.php` | NodeTest (3; 7 n/a); parser vectors |
| `TwigFilter`, `TwigFunction`, `TwigTest` and `DeprecatedCallableInfo`: options, dynamic `*` names, `getMinimalNumberOfRequiredArguments()`; the PHP callable is kept as its name | `AbstractTwigCallable.php`, `Twig{Filter,Function,Test}.php`, `DeprecatedCallableInfo.php` | parser vectors |
| Lazy traversal: `for`, sequence destructuring, `filter` (a `CallbackFilterIterator` over an `IteratorIterator`), `slice`/`first` (a `LimitIterator`, `[]` for its `OutOfBoundsException`), `keys`, `length` and `empty` (`iterator_count()`), `join`, `in`, `has some`/`has every`, `find`, `map`, `reduce` and spreads. Each calls an `\Iterator`'s methods in PHP's order and stops where PHP stops, so infinite iterators work | `Extension/CoreExtension.php` | `lazy_iterators` findings set: the call log of a logging `Iterator`, recorded from PHP |
| `format` with `%g` and `%G` (precision, width, `-`, `+`, `0` flags) | `Extension/CoreExtension.php` (`sprintf()`) | `sprintf_g` findings set |
| `CallableArgumentsExtractor` (named and positional arguments against parameter specs) | `Util/CallableArgumentsExtractor.php` | unit tests; parser vectors |
| `DeprecationCollector`: the deprecations that parsing a list of templates, or the templates of a directory, triggers; templates with syntax errors are skipped | `Util/DeprecationCollector.php`, `Util/TemplateDirIterator.php` | DeprecationCollectorTest (1) |
| Extensions: `ExtensionInterface` definitions, `ExtensionSet` lookups with PHP's order and dynamic names; `CoreExtension` and `EscaperExtension` filters, functions, tests, tags and operators (definitions only) | `Extension/*.php`, `ExtensionSet.php` | parser vectors |
| Expression parsers: prefix, infix, precedence, associativity, precedence-change deprecations, arguments | `ExpressionParser/**/*.php` | ExpressionParserTest (31; 9 n/a; the 4 that render are in the integration crate); parser vectors |
| `Parser`: subparse, blocks, macros, imports, traits, embedded templates, documentation targets, child-template body cleanup, unknown tag/filter/function/test messages with suggestions, the node visitors at the end of each parse | `Parser.php` | ParserTest (33 of 33) |
| Node visitors and the traverser: correctness checks (content outside blocks, `extends` placement, `block` under a tag, macro calls without parentheses), optimizer (constant prints to text, direct block/parent output, `for` without `loop`), safe analysis, auto-escaping (`autoescape` option, `'name'` strategy, `autoescape` tag, `pre_escape`); one visitor set for each environment, as in PHP | `NodeTraverser.php`, `NodeVisitor/*.php`, `FileExtensionEscapingStrategy.php`, `Extension/OptimizerExtension.php` | CorrectnessTest (3), OptimizerTest (5), SafeAnalysisTest (1), FileExtensionEscapingStrategyTest (1); EscaperTest pending on the runtime; visitor vectors |
| Token parsers: every core tag (`apply`, `autoescape`, `block`, `deprecated`, `do`, `embed`, `extends`, `flush`, `for`, `from`, `guard`, `if`, `import`, `include`, `macro`, `sandbox`, `set`, `types`, `use`, `with`) | `TokenParser/*.php` | BlockTokenParserTest (7 of 7), TypesTokenParserTest (2); parser vectors |
| `Environment`: options `autoescape` and `optimizations`, extension registry, lexer from the registered operators, node visitors, `tokenize()`, `parse()`; the undefined filter, function, test and tag callbacks, which may return an error as the PHP callback throws (`guard` takes a `SyntaxError` as not defined) | `Environment.php` (parse side), `ExtensionSet.php`, `TokenParser/GuardTokenParser.php` | all of the above; EnvironmentTest callbacks; GuardTokenParserTest (1) |
| `Compiler`: Rust code generation, one module per template (and per embedded template) with a `CompiledTemplate` impl; dispatch paths for the mapped node classes, including sandbox nodes; PHP's line guess (`__line`) and unary-before-`**` precedence kept; `compile_set()` for a build script | `Compiler.php`, `Node/**/*.php` (`compile()`) | integration fixtures |
| Dates: the `date` and `date_modify` filters and the `date` function (`formatDate()`, `modifyDate()`, `convertDate()`): `DateTime`, `DateTimeImmutable`, timestamps and date texts, the zone argument (a name, a `DateTimeZone`, `false`), `DateInterval`, the extension's date formats and zone; on php2rust-date | `Extension/CoreExtension.php` | integration fixtures `filters/date*.test`, `functions/date*.test` |
| Enums: the `enum` and `enum_cases` functions (`EnumFunction`, `EnumCasesFunction`): a constant name checked at compile time, a dynamic one at run time, with upstream's messages; the application's enums are registered in `CoreOptions::enums` (php2rust-value's `Registry`) | `Node/Expression/FunctionNode/Enum*.php`, `Extension/CoreExtension.php` | integration fixtures `functions/enum*/*.test` |
| Sandbox: `SecurityPolicy` (strict mode and its deprecations), `SecurityPolicyInterface`, `SecurityChecker` (source policies, to-string and spread checks), `SandboxExtension`, the `Sandbox` class (a strict policy and a dedicated environment); the sandbox node visitor (used tags, filters, functions and tests; `CheckToStringNode` from the callables' parameter specs) and nodes; the runtime checks (tags, filters, functions and tests before a template displays, traits, methods, properties, `__toString()`, arrow callables, `column`, `include(sandboxed)`, the `sandbox` tag) with PHP's line guesses; `TemplateWrapper` refused by another environment | `Sandbox/*.php`, `Extension/SandboxExtension.php`, `NodeVisitor/SandboxNodeVisitor.php`, `Node/{CheckSecurity,CheckSecurityCall,CheckToString,Sandbox}Node.php`, `TemplateWrapper.php` | SandboxTest (30; 3 n/a); legacy `Extension/SandboxTest` (130; 6 n/a); sandbox parser vectors; integration fixtures `tags/sandbox/*.test`, legacy fixtures |
| `SandboxBridgeExtension` (`render_sandboxed`: the `output_strategy` literal checked at compile time, not passed to the runtime, and the output safe for it) and `SandboxBridgeRuntime`; runtime loaders (`RuntimeLoaderInterface`, `FactoryRuntimeLoader`, `ContainerRuntimeLoader` over a PSR-11 `ContainerInterface` (php-fig--container-rs; the runtime is the container's `Value`), `addRuntimeLoader()`, `getRuntime()`: a runtime is made on first use and kept) | `Extension/SandboxBridgeExtension.php`, `Runtime/SandboxBridgeRuntime.php`, `Node/Expression/FunctionNode/RenderSandboxedFunction.php`, `RuntimeLoader/*.php`, `Environment.php` | SandboxBridgeExtensionTest; FactoryRuntimeLoaderTest; ContainerRuntimeLoaderTest; EnvironmentTest `testAddRuntimeLoader`; the `sandbox_bridge` and `environment_runtime_loader` sets recorded from PHP |
| `DebugExtension` (`dump`, on php2rust-value's `var_dump()`), `StringLoaderExtension` (`template_from_string`: the strings known at build time are compiled by `compile_set()` under `createTemplate()`'s names, `xxh128`; a string template that does not parse gives its error when loaded), `convert_encoding` (php2rust-iconv) | `Extension/DebugExtension.php`, `Extension/StringLoaderExtension.php`, `Environment.php` (`createTemplate()`), `Extension/CoreExtension.php` | integration fixtures `functions/dump*.test`, `functions/*template_from_string*.test`, `tags/macro/import_from_string_template.test`, `filters/convert_encoding.test` |
| Loaders: `LoaderInterface` (`Loader`), `ArrayLoader`, `ChainLoader`, `FilesystemLoader` (namespaces, path order, `..` confinement, caches and messages, over a `FileSystem` trait; `template_names()` lists the files for a build step); `CompiledLoader` finds a name's compiled template by the loader's cache key and source, so the environment loads another template when the loader resolves the name to another file; `Error::file()`/`line()` (`getFile()`/`getLine()` from the source path) | `Loader/*.php`, `Environment.php` (`getTemplateClass()`, `load()`), `Error/Error.php` | Loader/ArrayTest, ChainTest, FilesystemTest; EnvironmentTest `testLoadFollowsALoaderThatResolvesANameDifferently`; ErrorTest FilesystemLoader tests |
| Third-party tags (ux-twig-component's `ComponentTokenParser`, `PropsTokenParser`, `ComponentLexer`): an extension's token parsers build statement nodes of its own classes (`statement::extension_node()`, and `extension_output_node()` for `NodeOutputInterface`, refused outside blocks in a child template), which it compiles with `Extension::compile_statement()` (`Compiler::write_line()`, `indent()`, `outdent()`, `add_debug_info()`, `expr()`, `capture()`, `subcompile()`); embedded templates with an index the parser sets; `Blocks::iter()` and `Template::index()` for the outer blocks; a `Lexer` subclass that overrides `tokenize()` (`LexerOverride`, `Lexer::with_override()`, `tokenize_base()` for `parent::tokenize()`), set with `Environment::new_lexer()` and `set_lexer()` | `Environment.php` (`setLexer()`), `Lexer.php`, `Node/NodeOutputInterface.php`, `Extension/ExtensionInterface.php` | `extension_api` sets: a test extension (`shout`, `defaults`, `frame` tags and `FrameLexer`) recorded from PHP 8.4 Twig (`oracle/recorders/twig_extension_api.php`) |
| `AttributeExtension` over `ClassMetadata` (each public method, its parameters with their named type, its `AsTwigFilter`/`AsTwigFunction`/`AsTwigTest` attributes and Rust function), written by the converter; upstream's options, `needs_environment` from a first `Twig\Environment` parameter, `is_variadic`, the minimal-argument `LogicException` and replacement by name; registered under the class it reads (`getExtension($class)`); `ExtensionSet::get_extension()`/`extensions()` | `Extension/AttributeExtension.php`, `Attribute/AsTwig*.php`, `ExtensionSet.php` | AttributeExtensionTest |
| 3.31 and 3.32: the `true` and `false` tests; `Markup` safe for some strategies only; `BlockChain::getBlockSource()`; `getRuntime()` and `getExtension()` that find each other's classes; `loop` and `_context` in nested loops, parent blocks and `else`; the escaping strategy of macros and embedded blocks inside `autoescape`; the sandbox's checks of operators, test inputs and results, spreads, assignments, `embed` parents and string-coerced children of an extension's nodes (`Extension::string_coerced_child_names()`) | `CHANGELOG`, 3.31.0 to 3.32.1 | the upstream test of each entry (`parity/twig/twig.tsv`) |
| Runtime: `Template` (blocks, parents, traits, macros, `load()`, `display()`, `render()`, error line guess, the `Template` objects of `debug_backtrace()` as `template::backtrace()`, and the innermost one with the template line of its running statement, as `getDebugInfo()` maps its frame's line, as `template::current_line()`), `TemplateWrapper`, `Markup`, `MacroNamespace`, `TwigMacro`, the compiled-template loader, `EscaperRuntime` (all built-in strategies, custom escapers, safe classes), the `CoreExtension` runtime methods (filters, functions, tests, `getAttribute()`, `include`, `source`, arrow functions) and the multibyte string functions they call | `Template.php`, `TemplateWrapper.php`, `Markup.php`, `MacroNamespace.php`, `TwigMacro.php`, `Loader/*.php`, `Runtime/EscaperRuntime.php`, `Extension/CoreExtension.php` | integration fixtures; `backtrace()` and `template_line()` sets in `extension_api.json` (recorded) |
| Objects for a container (`twig::object`, no PHP file: the port's adapter): `Twig\Environment`, `FilesystemLoader`, any extension and runtime loader, and `ContainerRuntimeLoader` over a container object, as PHP objects (`Value`s) a symfony-rs container builds and calls (`addExtension()`, `addGlobal()`, `addRuntimeLoader()`, `addPath()`, `registerUndefined*Callback()`, `getExtension(CoreExtension::class)->setDateFormat()`..., `render()`); each is a handle to the Twig object, which stays on the thread that made it; a runtime a container gives is found behind its handle (`runtime_of()`) | `Environment.php`, `Loader/FilesystemLoader.php`, `Extension/CoreExtension.php`, `RuntimeLoader/ContainerRuntimeLoader.php` | object tests; the `environment_object` set (a template a loader object finds, rendered with the core options set through the objects) |
| Profiler: `Profile` (times, serialization), `ProfilerExtension` and its node visitor (a profile for each template display, block and macro, entered and left by the compiled template), `EnterProfileNode`/`LeaveProfileNode`, the text, HTML and Blackfire dumpers; a subclass's extension gives its own hooks (`Extension::profiler()`) | `Profiler/**/*.php`, `Extension/ProfilerExtension.php` | ProfileTest; TextTest, HtmlTest, BlackfireTest; BlockChainTest's profiler test; `profiler.json` (profile trees and outputs of 5 scenarios recorded from Twig: inheritance, embed, include, macros, nested blocks, traits, `__internal_` names, two renders) |

Parser vectors: 854 templates (all upstream fixture templates and edge
cases) parsed by real Twig with the node visitors off and the extensions of
`IntegrationTest`. The full node tree (classes, attributes, lines, tags,
documentation, source names), or the error's class, message and line, and
the deprecations must match. Visitor vectors: the same templates and 113
more cases (`tests/data/parser_visitors_extra.json`, each with its
`autoescape` and `optimizations` options) parsed with the node visitors
on, except the sandbox visitor.

Integration fixtures: `tests/integration` compiles every case of
upstream's `tests/Fixtures/**/*.test` (with the `.legacy.test` cases) to
Rust in its build script and runs it against what real Twig did
(`IntegrationTest::testIntegration` and `testLegacyIntegration`, with
`IntegrationTest`'s sandbox extension): 501 of 521 cases pass, 1 is
pending (listed with the reason in
`tests/integration/tests/data/integration_pending.txt`),
19 are skipped: data with objects the port cannot build from what the
recorder writes (`SimpleXMLElement`, `SplObjectStorage`, `SplFileInfo`,
`CallbackFilterIterator`, a resource, objects that refer to each other,
a generator read lazily), the `use_yield` option, and false
`--CONDITION--`s. In that crate, the fixtures' own `--DATA--` classes
are in `src/classes.rs`; `tests/sandbox_test.rs` ports
`tests/Sandbox/SandboxTest.php`, with the templates of each test in
`tests/data/sandbox_templates.json`, compiled by the build script;
`tests/legacy_sandbox_test.rs` ports the legacy
`tests/Extension/SandboxTest.php` the same way
(`tests/data/legacy_sandbox_templates.json`, with the callables, classes
and tags of the test in `src/legacy_sandbox*.rs`); `createTemplate()`
(`Environment::create_template()`) loads a string that the set compiled
with `compile_set_with()`.

Not yet ported: the `path()`/`app.request` hooks (after the HTTP path
merges). The PHP template cache does not apply (T031).

### Known differences from PHP

To revisit later; each is a choice made for the ahead-of-time compiler or
a gap in the PHP behaviour crates.

| Area | PHP | This port | Why |
|---|---|---|---|
| `template_from_string()` (StringLoaderExtension) | Compiles any string at run time | A string literal passed to it, or set to a variable with `{% set %}` in the same template and then passed, is compiled at build time (`compile_set()`); any other string gives a runtime error | Decision T035 (`DECISIONS.md`): templates are compiled to Rust ahead of time; a second engine (an interpreter) would duplicate the compiler |
| `Twig\Environment` built by a container (`twig::object`) | The extensions are initialized at the first filter, function, tag or template lookup; until then `addExtension()` works | The environment is built at the first call that needs it (`render()`, `getExtension()`, `getGlobals()`...), with the extensions added so far; a later `addExtension()` is the `LogicException` PHP throws once they are initialized. The `cache` and `auto_reload` options are ignored, a callable `autoescape` option, a `DateTimeZone` given to `setTimezone()` and an undefined-callable callback that returns a Twig callable (rather than `false` or throwing) are refused | `Environment` takes its extensions when it is made; templates are compiled ahead of time (T031); the refused values are PHP objects the port cannot turn into Rust ones |
| `dump()` (DebugExtension) | `var_dump()` of any value | Objects are refused (a logic error) | php2rust-value's `var_dump()` has no object handles (`#3`) or property visibility |
| `convert_encoding` | glibc's `iconv()`, any charset | UTF-8, UTF-16/32, UCS-2, ASCII, Latin-1, Latin-9, Windows-1252, ISO-2022-JP (php2rust-iconv); other charsets are a logic error | Only these charsets are checked against glibc's answers; decision T036 |
| `createTemplate()` | Compiles any string at run time | Loads a string compiled at build time (`compile_set_with()`); any other string gives a runtime error | As `template_from_string()` (T035) |
| Callable strings (`sort("strnatcasecmp")` and the other arrow filters, deprecated since Twig 3.15) | Any PHP function | `strnatcmp`, `strnatcasecmp`, `strtoupper`, `strtolower`, `trim`, `intval`, `is_string`, `is_int`; others are not callable | There is no PHP function table; php2rust-value could hold one later |
| `constant` and PHP's own constants | Every constant of the running PHP is known; reading `E_STRICT` triggers PHP's deprecation | Those in `tests/data/constants.json` are known, with PHP 8.4.27's values (`PHP_EOL` is the platform's); another one, `E_STRICT` included, is undefined unless the application adds it to `CoreOptions::constants` |
| Sandbox string coercion of custom callables | `CallableParameters::isStringCoercionSafe()` reflects each parameter's type | A custom callable's parameter is unsafe (its `__toString()` is checked) unless declared `Parameter::coercion_safe()`; the core, debug and string loader callables match PHP (`tests/callable_parameters.rs`) | No PHP reflection; the conservative default can refuse a `__toString()` PHP would skip, never the reverse |
| Charset | Any charset `mbstring`/`iconv` handle (escaper, `length`, `slice`, `random`, `reverse`, `shuffle`) | The escaper, `random`, `reverse` and `shuffle` convert a string through UTF-8 as upstream does, with php2rust-iconv's charsets (as `convert_encoding`); the `html` strategy keeps an invalid sequence of a multibyte charset (Big5, EUC-JP...), which PHP substitutes; `length` and `slice` read UTF-8 | Decision T036: an encoding crate is added when an application needs another charset for `mbstring` |
| File-extension escaping (`FileExtensionEscapingStrategy::guess()`) | `pathinfo()` follows the host: on Windows `\` also separates directories | Linux basename rules on every platform: only `/` separates directories, so on Windows `foo\bar.js` is read as one name | Decision T018: template names are logical names, and a template must compile to the same strategy wherever it is built |
| `AttributeExtension` | Reflects the class's methods and attributes at run time; a `LogicException` comes at the first lookup of a callable | Reads the metadata the converter wrote from the PHP attributes; the `LogicException` comes when the `Environment` is made; no `getLastModified()` | Decision T032: Rust has no reflection over methods, and the metadata is static in the PHP source |
| Loaders and cache | A loader's template is compiled when first loaded, into a cache of PHP classes | The loaders resolve names with PHP's rules at run time, but the templates they find must have been compiled by a build step (`CompiledLoader`); a source that was not compiled is a `LoaderError` (`Template "X" was not compiled: its source is not the one the build read.`). A `TemplateWrapper` reloads its template by name, so after the loader resolves the name to another file an old wrapper renders the new template. No runtime cache. `phar://` paths are not directories | Decision T031: templates are compiled to Rust ahead of time; the PHP class cache does not apply |
| Output | `display()`, `stream()`, `flush` and yield-based streaming | Render collects the output into one buffer; `flush` emits nothing | Decision T019: a streaming API is added if the HTTP layer needs one |
| Extensibility | PHP subclasses of nodes and parsers, reflection helpers, `#[AsTwig*]` discovery, `twig_*` legacy functions | Typed Rust registrations; closed node and parser types | Decisions T037 and T032: discovery metadata is generated at conversion time |
| Interleaved renders | Two streams (generators, fibers) can alternate | A render runs to its end | Decision T019; the four upstream tests of this are `n/a` |
| Profile memory (`Profile::getMemoryUsage()`, `getPeakMemoryUsage()`) | `memory_get_usage()` and `memory_get_peak_usage()` at enter and leave | Always 0 (the dumpers print `0` for Blackfire's `mu` and `pmu`) | Rust's allocator keeps no such counters |
| `Profile::unserialize()` of a child that is not a profile | The child (a `__PHP_Incomplete_Class`) stays in `getProfiles()` | The child is left out | A profile's children are `Profile`s in Rust |
| PHP references in arrays | An array can hold a reference to itself (`$a[] = &$a`); the sandbox's string checks skip a reference they have seen | Arrays are values with no references, so no array contains itself; the checks track object cycles (`\Traversable`s) as PHP does | php2rust-value has no reference type (T004) |
| A `whitespace_line_chars` class that does not compile | Each `preg_match()` with a closing-tag pattern raises the warning `preg_match(): Compilation failed: ... at offset N` and matches nothing | The closing-tag patterns match nothing, with no warning | The PCRE2 message and its offset in upstream's whole pattern are not available; the class is compiled on its own (T041) |
| A `whitespace_line_chars` text with a `]` after its first character | The `]` ends the class and the rest becomes part of upstream's pattern | The whole text is one class (`[<text>]` compiled on its own, which fails or differs) | The class is a set of bytes kept per lexer (T041) |
| `addFilter()`, `addFunction()`, `addTest()`, `addTokenParser()`, `addNodeVisitor()` (StagingExtension) | The callable or object is added to the environment until its extensions are initialized | `Environment::add_filter()` and the other `add_*` methods take `&mut self`, so they come before the environment is shared; a callable must name the Rust function compiled templates call (`TwigCallable::rust()`), and a node visitor is given as a function that makes one for each parse. The errors are PHP's (`tests/staging_extension_test.rs`, 19 recorded cases) | Templates are compiled to Rust ahead of time; a node visitor keeps its state per parse (see `Extension::node_visitors()`) |
| An invalid `optimizations` mode | Any first use of the extensions (`tokenize()`, `getFilter()`, a parse) throws `InvalidArgumentException` | The first parse fails with it; `tokenize()` and the callable getters do not check the mode | `Extension::node_visitors()` cannot fail, so the optimizer's visitor carries the error (T016) |
| The `filter` filter's iterator | `CallbackFilterIterator` can be traversed anywhere, and its callback also gets the inner iterator | Traversed only by the environment that renders it (elsewhere `traverse()` gives a `LogicException`); the arrow gets the value and the key | a Twig arrow function is called through its environment |
| Objects without `PhpObject::iterator()` | An `Iterator` is read one call at a time | An object that only implements `PhpObject::traverse()` gives all its items at once | such objects have no lazy iterator to call |

Vectors: `scripts/record.sh twig-lexer` runs
`oracle/recorders/twig_lexer.php` and writes `tests/data/lexer.json`;
`scripts/record.sh twig-parser` runs `oracle/recorders/twig_parser.php` and
writes `tests/data/parser.json` (visitors off) and
`tests/data/parser_visitors.json` (visitors on) and
`tests/data/parser_sandbox.json` (with the sandbox visitor);
`scripts/record.sh twig-callable-parameters` writes
`tests/data/callable_parameters.json` (the parameters of the core
callables, for the sandbox's to-string checks);
`scripts/record.sh twig-constants` writes `tests/data/constants.json`
(the PHP constants the `constant` function knows by itself).

Dependencies: `php-pcre` (php2rust-regex) checks the `matches` regex as PHP's
`preg_match()` does; `php-value` and `php-date` (workspace, from
php2rust-compatibility-tools) for PHP's values and dates; `php-iconv`
(php2rust-iconv, `ext/iconv`) for `iconv()`;
`twox-hash` for `createTemplate()`'s `xxh128` names (as symfony-config and
symfony-http-foundation use it); `symfony-deprecation-contracts`
(from symfony-rs) for `trigger_deprecation()`.

## Licence

BSD-3-Clause, see [LICENSE](LICENSE). Twig's source and tests are
copyright the Twig Team (BSD-3-Clause); the port keeps their notice.

