<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# php2rs-twigphp-twig-extra-bundle

A port of `twig/extra-bundle` v3.32.0
(`6e062c19`) for the [php2rs-twigphp-twig](../..) compiler and runtime (library
name `twig_extra_bundle`). twig/extra-bundle is copyright (c) Fabien
Potencier, MIT ([LICENSE](LICENSE)). Unofficial, not affiliated with or
endorsed by Twig or Symfony.

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `Extensions`: the catalog of the eight Twig extra packages (name, class, short class name, Composer package, filters, functions, tags, in upstream's order); `getClasses()`; `getFilter()`, `getFunction()` and `getTag()` (the first package that lists the name, compared as bytes, else none) | `Extensions.php` | ExtensionsTest (2 ported, 1 n/a); `getClasses()` and the three lookups of every listed name and of names not listed, recorded from PHP |
| `MissingExtensionSuggestor`: `suggestFilter()`, `suggestFunction()` and `suggestTag()` throw upstream's `SyntaxError` for a listed name and give `false` otherwise; as the undefined-filter, -function and -tag callbacks of an environment, the error carries the template name as PHP's does | `MissingExtensionSuggestor.php` | 25 templates compiled with the callbacks registered (`compileSource()`), recorded from PHP 8.4.27 (`tests/data/extra_bundle.json`, `oracle/recorders/twig_extra_bundle.php`, `scripts/record.sh twig-extra-bundle`): all equal |
| `Configuration`: the `twig_extra` tree (each package's node can be disabled when its extension class exists, else enabled; the `commonmark` options with their defaults and checks); `class_exists()` asks the container's `ClassRegistry` | `DependencyInjection/Configuration.php` | the config 17 scenarios process to, or their exception, recorded from PHP (`tests/data/extra_bundle_di.json`, `oracle/recorders/twig_extra_bundle_di.php`, `scripts/record.sh twig-extra-bundle-di`): all equal |
| `TwigExtraExtension`: alias `twig_extra`; loads `suggestor.php` when `kernel.debug` is set, the file of each enabled package, and, for markdown with `CommonMarkConverter` installed, `markdown_league.php` with the `commonmark` options as the converter factory's `$config` | `DependencyInjection/TwigExtraExtension.php` | TwigExtraExtensionTest (1); the definitions (class, parent, public, tags, arguments, factory) and aliases of a compiled container in the same 17 scenarios (installed packages, league/commonmark or not, debug, merged configs, disabled packages, errors), recorded from PHP: all equal |
| `MissingExtensionSuggestorPass`: with `kernel.debug` set, the `twig` definition calls `registerUndefinedFilterCallback`, `registerUndefinedFunctionCallback` and `registerUndefinedTokenParserCallback` with `[twig.missing_extension_suggestor, suggest…]` | `DependencyInjection/Compiler/MissingExtensionSuggestorPass.php` | 6 containers (debug on, off, as a string; no `twig`, `twig` an alias; no parameter) processed, recorded from PHP (`tests/data/extra_bundle_passes.json`, `oracle/recorders/twig_extra_bundle_passes.php`, `scripts/record.sh twig-extra-bundle-passes`): all equal |
| `TwigCachePoolPass`: when `.twig.cache.inner`'s class, found through its parents (definitions or aliases), is a `TagAwareAdapterInterface`, `twig.cache` becomes an alias of it; `is_a()` asks the container's class registry | `DependencyInjection/Compiler/TwigCachePoolPass.php` | 15 containers (no services, tag-aware or not, by class or parent chain, parent missing, no class, unknown or parameter class) processed, recorded from PHP: all equal |
| The service definitions of `Resources/config/*.php` (cache, clock, cssinliner, html, inky, intl, markdown, markdown_league, string, suggestor), as Rust ports registered on the `PhpFileLoader` | `Resources/config/*.php` | the same scenarios |
| `LeagueCommonMarkConverterFactory`: `new CommonMarkConverter($config)` with each tagged extension added, by class; the converter is twig/markdown-extra's `league::CommonMarkConverter` (league--commonmark-rs, with every option and league's own extensions) | `LeagueCommonMarkConverterFactory.php` | Rust tests: IntegrationTest's Kernel's `StrikethroughExtension` gives the `<h1>Hello <del>World</del></h1>` IntegrationTest asserts, through `LeagueMarkdown` and `MarkdownRuntime` |
| `TwigExtraBundle`: `build()` adds `MissingExtensionSuggestorPass` and `TwigCachePoolPass` (priority 64), both before optimization; its container extension is `TwigExtraExtension` | `TwigExtraBundle.php` | TwigCachePoolPassTest (2 of 2): upstream's micro kernel with FrameworkBundle, TwigBundle and this bundle, booted on symfony-rs's kernel, gives upstream's `twig.cache` (a `TagAwareAdapter` over a `FilesystemAdapter`, or the `RedisTagAwareAdapter` itself), and the same pools as PHP's container (`tests/data/cache_kernel.json`, `oracle/recorders/twig_extra_bundle_kernel.php`, `scripts/record.sh twig-extra-bundle-kernel`, which also records the kernel's class metadata) |
| The run-time classes of the services (`register_classes`): the extensions of cache, cssinliner, html, inky, intl and string, each with the Cargo feature of that name; the Markdown extension, runtime, converters and converter factory, and the extensions of league/commonmark that an application tags. Not there: the clock extension and the runtime of the `cache` tag | none | `tests/services_test.rs`; IntegrationTest makes its Markdown services with them |

ExtensionsTest checks the catalog against the eight extra packages, all in
this repository.

## Differences from PHP

[docs/differences.md](../../docs/differences.md#twigextra-bundle-3320) lists them, with their reasons and
tests.

## IntegrationTest

IntegrationTest renders its fixture template through the `twig` service
of its booted kernel (`tests/integration_test.rs`): symfony-rs's
FrameworkBundle and TwigBundle with this bundle, on the classes PHP
declared for the same kernel (`tests/data/integration_kernel.json`,
`scripts/record.sh twig-extra-bundle-integration`). The test declares
the Rust constructors of the services `markdown.php`,
`markdown_league.php` and `cache.php` define (the `twig.runtime.cache`
runtime is not made: the template has no `cache` tag), and `build.rs`
compiles the template, as an application compiles the templates its
`twig` service loads. The workspace patches symfony-rs's git dependency
on this repository to the local crates, so the `twig` service runs on
this workspace's twig. Without the container, register the suggestor's
callbacks on the environment yourself (the crate docs show how).
