# Twig port decisions

These are the boundary decisions of `PLAN.md` Phase 3. Each entry says
what the port does, why, what happens to the ledgers, and other options
a later refactor can pick up. A decision can be revisited when an
application that is being ported needs something it excludes. Change the
entry and the ledger rows together.

Ledger conventions:

- Rows that a decision excludes are `n/a` in `parity/twig/twig.tsv`, and
  in `parity/source-audit.tsv` for sources. The reason starts with the
  decision ID, and the row is listed in `parity/na-test-audit.tsv`.
- Rows for work that a decision defers ("support it when an application
  needs it") stay `pending`. Their `parity/pending-classification.tsv`
  note names the decision.

## T035: runtime string templates

- **Date:** 2027-01-01. Replaces the decision of 2026-11-26 (confirmed on
  2026-12-03) to load only strings that were compiled at build time.
- **Decision:** The running program reads the strings that the build did
  not know. `src/interpreter/` makes closures of the parsed template;
  each node class calls the same functions of `twig::runtime`, in the
  same order, as the code that `src/compiler.rs` writes for it. Templates
  that are known at build time stay compiled.
- **Why:** An application needs it: Bolt renders the Twig code that an
  editor writes in a field (`allow_twig`). The lexer, the parser, the
  node visitors and the runtime are already in the program, so only the
  last step, from nodes to actions, is new.
- **Consequences:**
  - A change of a node in `src/compiler.rs` needs the same change in
    `src/interpreter/`. The checks run the integration tests with both
    engines (`scripts/interpreter_check.py`).
  - An extension with its own node classes implements `interpret_node()`
    or `interpret_statement()` also, or the program gives the code of its
    tags to `twig::interpreter::tags::add()`. Without them, such a tag in a
    run-time template is an error.
  - A program has no list of its functions by name. The build script
    writes the list (`compile_functions()`), and the program gives it to
    `twig::interpreter::functions::add()` one time.
  - `Environment::interpret_templates(true)` reads the loader's templates
    at run time too. The tests use it. It is off by default, because
    compiled code is faster.
  - An environment keeps the last 1,000 string templates.
  - The stack for a deep template comes from the heap (`with_room`), as
    in PHP, because a user can write the template.
- **Other options:**
  - **A MiniJinja-style interpreter crate for a safe subset:** Its
    semantics differ from Twig's (filters, tests, sandbox).
  - **Runtime compile and `dlopen`:** Deployment then needs rustc, each
    new string waits for it, and the security exposure is large.
  - **Build time plus a list of allowed strings:** The application has to
    know its strings.

## T037: custom node and parser subclasses, reflection, legacy facades

- **Date:** 2026-12-03.
- **Decision:** Exclude them. Extension authors register typed Rust
  items (callables, token parsers, node visitors, expression parsers).
  PHP subclassing of nodes, reflection-based argument helpers and
  deprecated facades are not ported.
- **Why:** The port models nodes, parsers, tokens and callables as closed
  Rust types, so a match covers every case and the compiler can generate
  code for each one. PHP's open class hierarchy has no direct
  equivalent. The excluded APIs are deprecated in Twig 3, or they exist
  only to support PHP reflection.
- **Consequences:**
  - These rows become `n/a`:
    - the 12 `Node/Expression/CallTest` methods (the deprecated reflected
      `getArguments` helper)
    - `CustomExtensionTest::testGetInvalidOperators` (the deprecated
      `getOperators()` table)
    - `LegacyDebugFunctionsTest::testDump` and
      `LegacyStringLoaderFunctionsTest::testTemplateFromString` (the
      `twig_*` function facades)
  - These sources become `n/a`: `src/ExpressionParser.php`,
    `src/OperatorPrecedenceChange.php`, `src/Resources/debug.php`,
    `src/Resources/escaper.php` and `src/Resources/string_loader.php`.
  - The legacy core wrappers (`LegacyCoreTest`, `src/Resources/core.php`)
    stay `pending`. They carry sandbox regressions, and T005 (Phase 4)
    decides them.
  - The nine existing `custom_node_class` `n/a` rows now also have this
    decision behind them.
- **Other options for a future refactor:**
  - **Trait objects for custom nodes and parsers:** Add a `dyn CustomNode`
    variant that compiles through a trait method. This is open to
    extension, but the generated code then calls through vtables and
    exhaustive matching is lost for those nodes.
  - **A plugin registry:** Extensions register node kinds by name with
    compile and visit callbacks. This is closer to PHP's open set, but
    there is less type checking, and the registry has to exist when
    templates are built.
  - **A macro-based DSL:** A `twig_node!` macro generates a node type and
    its compile code. This is idiomatic and checked by the compiler, but
    every custom node then needs Rust source in the application.
  - **Port the legacy facades as thin wrappers:** Add the `twig_*`
    functions and `ExpressionParser` methods that delegate to the modern
    code. This is cheap where a codebase still calls them, but it keeps
    deprecated surface area alive.

- **Update (2026-12-09):** ux-twig-component's `ComponentNode` and
  `PropsNode` are statement nodes of a third-party class. They use the
  plugin-registry option above, in the shape cache-extra's `CacheNode`
  already had for expressions: an extension's token parser builds an
  `ExtensionNode` or `ExtensionOutputNode` (with `NodeOutputInterface`)
  that names the extension and the PHP class, and the extension's
  `compile_statement()` writes its Rust code. Matches stay exhaustive:
  the two variants stand for every such class. `ComponentLexer` (a
  `Lexer` subclass) is a `LexerOverride` on the lexer that
  `set_lexer()` gives the environment.

## T005: legacy core wrappers (`src/Resources/core.php`)

- **Date:** 2026-12-03, under T037 (accepted on 2026-12-03).
- **Decision:** Exclude the deprecated `twig_*` functions of
  `src/Resources/core.php`, as T037 excludes the other `twig_*` facades.
  T037 kept them pending until Phase 4 checked their sandbox regressions.
- **Why:** The wrappers exist for PHP templates compiled by older Twig
  versions, which a Rust port never has. Their regressions (a non-Closure
  arrow is refused in a sandbox, globally or by source policy; `column`
  checks property access) are checks of the modern filters they call,
  and those are ported in `Extension/SandboxTest` (`legacy_sandbox_test.rs`:
  the arrow and column tests, with a global sandbox and with a source
  policy).
- **Consequences:** The 13 `LegacyCoreTest` methods and
  `src/Resources/core.php` become `n/a`.
- **Other options for a future refactor:** Port the wrappers as thin
  functions over the modern runtime, with the caller's source passed in
  place of PHP's backtrace lookup, if a converted codebase calls them.

## T032: attribute-based extension discovery and runtime loaders

- **Date:** 2026-12-03.
- **Decision:** Generate the metadata at conversion time. The converter
  that ports an application's PHP extensions reads `#[AsTwigFilter]`,
  `#[AsTwigFunction]` and `#[AsTwigTest]` and writes explicit typed
  registrations. Runtime loaders (factory/container) and the
  `StagingExtension` rules are ported when an application needs them.
- **Why:** Rust has no runtime reflection over methods. The metadata is
  static in the PHP source, so it can be computed once, before the build.
- **Consequences:**
  - The 8 `AttributeExtensionTest` methods and the 4 runtime-loader
    methods (`FactoryRuntimeLoaderTest`, `ContainerRuntimeLoaderTest`)
    stay `pending`, noted with this decision. They are Phase 6 work.
- **Other options for a future refactor:**
  - **Proc-macro attributes on Rust impls:** `#[twig_filter]` on a method
    generates the registration. This is idiomatic Rust, and it keeps the
    metadata next to the code after conversion.
  - **build.rs scanning:** A build script parses the Rust sources and
    collects the attributes. This needs no proc-macro crate, but parsing
    source in build.rs is fragile.
  - **Manual registration:** Extension authors write the registrations
    by hand. This is the simplest option, but it is error-prone when a
    callable's options (safety, sandbox allowance) must match PHP.

## T031: filesystem loader and cache

- **Date:** 2026-12-03.
- **Decision:**
  - Support a build-time resolver with the same path-confinement and
    missing-template rules as `FilesystemLoader` and `ChainLoader`.
  - Exclude the PHP bytecode cache (`CacheInterface`, `FilesystemCache`,
    `ChainCache`, `ReadOnlyFilesystemCache`, `NullCache`).
- **Why:** Twig's cache stores compiled PHP classes. Here the compiled
  templates are Rust code in the binary, so there is nothing to cache or
  invalidate at run time. Loader rules (namespaces, `..` confinement,
  error messages) still decide which template a name means, so they have
  to match.
- **Consequences:**
  - The 25 `Cache/*Test` methods and the 6 `src/Cache/` sources become
    `n/a`.
  - The 25 loader methods (`Loader/ArrayTest`, `Loader/ChainTest`,
    `Loader/FilesystemTest`) stay `pending`, noted with this decision.
    They are Phase 6 work.
- **Other options for a future refactor:**
  - **A runtime filesystem loader with an interpreter:** Load and render
    templates from disk at run time. T035's interpreter can do it
    (`Environment::interpret_templates()`), but it is not the default.
  - **`include_dir`-style embedding:** Embed the template sources in the
    binary for `getSourceContext()`, error excerpts and `exists()`. This
    is cheap, but it only covers source access, not compilation.
  - **Hot reload in development:** In debug builds, watch the template
    directories and rebuild on change, similar to `auto_reload`. This
    improves the development loop without changing production.

## T036: non-UTF-8 charsets

- **Date:** 2026-12-03.
- **Decision:** Support them through an existing encoding crate when an
  application needs it. Otherwise exclude them. Until then the escaper,
  `length`, `random` and `reverse` assume UTF-8, and `convert_encoding`
  covers the charsets of php2rust-iconv.
- **Why:** Symfony applications run in UTF-8 almost without exception. A
  charset layer should be added for a real need, with oracle tests for
  that charset.
- **Consequences:**
  - `CoreTest::testRandomFunctionOnNonUTF8String` and
    `CoreTest::testReverseFilterOnNonUTF8String` (ISO-8859-1) stayed
    `pending` until 9 December 2026. Then Daniel asked for every pending
    test to be finished: `random`, `reverse` and `shuffle` now call
    `convertEncoding()` (php2rust-iconv) as upstream does, so these two
    tests are ported. The `mbstring` part (escaper, `length`) stays UTF-8.
    Since Twig 3.32.1 the escaper converts through UTF-8 as upstream does,
    with the same charsets.
  - The README lists the difference.
- **Other options for a future refactor:**
  - **`encoding_rs`:** Fast, maintained, and the WHATWG set of
    encodings. Its names and error handling differ from PHP's mbstring
    and iconv, so mapping is needed.
  - **php2rust-iconv everywhere:** It already matches glibc `iconv()`
    for `convert_encoding`. Using it for the escaper and string helpers
    keeps one PHP-compatible path, but only for its listed charsets.
  - **Reject at the boundary:** The environment accepts only UTF-8 and
    fails at construction for other charsets. This is explicit and
    simple, but it is a hard error where PHP works.

## T019: streaming and flush

- **Date:** 2026-12-03.
- **Decision:** Support a streaming render API if Symfony's HTTP layer
  needs it. Until then, render collects the output into one byte buffer,
  `flush` emits nothing, and `display()`/`stream()` are not exposed.
- **Why:** Buffered output is enough for a normal response, and a
  streaming API should take the shape the ported HTTP layer actually
  uses.
- **Consequences:**
  - The display and stream sandbox tests stay ported with a buffered
    render, recorded in `parity/ported-test-audit.tsv` (T022).
  - No pending test depends only on streaming. The `TemplateTest`
    `displayBlock` cases check errors that a buffered render also shows,
    so they remain ordinary Phase 4 work.
- **Other options for a future refactor:**
  - **An `Iterator` of chunks:** Render yields byte chunks, as PHP's
    `use_yield` does. This is simple to consume, but the generated code
    has to become resumable.
  - **A `Write` sink:** Render writes into `&mut dyn Write`, and `flush`
    calls `Write::flush`. This is the closest match to PHP's `echo` and
    `flush()`, and it is easy to adapt to buffers and sockets.
  - **An async stream for hyper/axum:** Render produces a `Stream` of
    `Bytes`. This fits async HTTP servers, but every template function
    has to become async.

## T034: profiler

- **Date:** 2026-12-03.
- **Decision:** Port the profiler when the Symfony web profiler is
  ported.
- **Why:** The profiler's only consumer in a Symfony application is the
  web profiler and its data collector. Without them its data has no
  reader.
- **Consequences:**
  - The 16 profiler methods (`Profiler/ProfileTest` and the dumper tests)
    and the 9 profiler sources stay `pending`, noted with this decision.
    They are Phase 6 work.
- **Update (2026-12-09):** ported now. symfony/twig-bridge's
  `ProfilerExtension` (a subclass) is in the container of
  twig/extra-bundle's IntegrationTest, as in any debug Symfony
  application, so the bridge needs it before the web profiler.
- **Other options for a future refactor:**
  - **`tracing` spans:** Emit a span per template, block and macro. This
    integrates with the Rust observability tools, but it is not PHP's
    `Profile` tree, and the web profiler would need an adapter.
  - **A feature-gated profiler that mirrors PHP's `Profile` tree:** Port
    `Profile`, the enter/leave nodes and the dumpers behind a cargo
    feature. This gives exact parity for the web profiler, at no cost
    when the feature is off.
  - **No profiler:** Rely on external Rust profilers. This costs nothing,
    but there is nothing for the Symfony web profiler to show.

## T018: file-extension escaping basename rules

- **Date:** 2026-12-03.
- **Decision:** Keep Linux basename rules on every platform. The
  file-extension escaping strategy splits a template name on `/` only,
  as PHP's `pathinfo()` does on Linux, also when the port runs on
  Windows. This is a known difference from PHP on Windows.
- **Why:** Template names are logical names, not file paths, and the
  compiled templates must choose the same strategy wherever the binary
  is built or run. PHP's result depends on the host (`\` is also a
  separator on Windows), which a port should not copy into its output.
- **Consequences:**
  - `FileExtensionEscapingStrategyTest::testGuess` stays ported (all
    17 cases, which use `/`).
  - The README lists the difference: on Windows, PHP reads a name with
    `\` (`foo\bar.js`) by its last `\` part, the port by the whole
    name.
- **Other options for a future refactor:**
  - **Windows basename rules on Windows:** Split on `\` as well when
    the port runs on Windows, as PHP does. This matches PHP on each
    host, but the same template can then compile to a different
    escaping strategy depending on where it is built.
