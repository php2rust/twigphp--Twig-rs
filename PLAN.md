# Twig port plan

Plan for the pinned Twig 3.30.0 port after the audit of 2-3 December 2026.
`AUDIT.md` holds the evidence; this file decides the order of the work.
Neither file claims behavioral parity. A finding is closed only by a test
that fails before the fix and passes after it, with PHP (the oracle or the
pinned upstream test) as the reference.

## Where the port stands

| Area | State |
| --- | --- |
| Core test methods (`parity/twig/twig.tsv`) | 778: 439 ported, 239 pending, 100 n/a (67 by the Phase 3 decisions) |
| Core source files | 282: 229 mapped, 41 pending, 12 n/a by the Phase 3 decisions (`parity/source-audit.tsv`) |
| Integration fixtures | 490 recorded: 476 pass, 13 skipped, 1 pending |
| Extra packages | No crate yet; 44 pending test methods, 76 fixture files inventoried |

The audit of mapped tests, pending tests, n/a rows, fixtures and mapped
sources is complete enough to start fixing. Further audit happens per
phase, next to the code it concerns, not as a separate pass.

## Findings

IDs are stable; reference them in commits, tests and `AUDIT.md`. Severity:
**S** security, **B** observable behavior difference, **E** test evidence
weaker than it looks, **A** API or compatibility boundary.

| ID | Sev | Finding | AUDIT.md section | Status |
| --- | --- | --- | --- | --- |
| T001 | S | `MacroNamespace::get_declared`/`call` skip the defining template's sandbox policy check that PHP `getDeclared()` does | Mapped source comparison | fixed in PR #11 |
| T002 | S | `EscapeFilter` always selects the built-in escaper; a custom escaper callable (`template_escaper` false) is ignored | Mapped source comparison | fixed in PR #12 |
| T003 | S | `SandboxStateChangeTest` (16), sandbox bridge (10), sandbox deprecations (5), visitor (4) pending: re-entry, pre-warmed parent/include/macro paths unproven | Pending security regressions | fixed: state-change tests in PR #33 (no bypass found), bridge in PR #34, deprecation, visitor, sandboxed-include and undefined-callback tests in PR #35 |
| T004 | S | Legacy sandbox tests replace PHP's self-referencing `recursion` array with a finite copy; recursive arrays unproven | Further test and exclusion review | decided in PR #36: php2rust-value has no references, so no array can hold itself; object cycles are tracked as in PHP (`testSandboxHandlesCyclicTraversableWithoutStackOverflow`). README known difference |
| T005 | S | Legacy core wrappers (sort/filter/map/reduce/column, arrow checks) are absent; their sandbox regressions are unported | Escaper runtime test review | decided in PR #36 under T037: the 13 `LegacyCoreTest` methods and `src/Resources/core.php` are n/a (deprecated `twig_*` facades); the modern filters' sandbox checks are ported |
| T006 | S | Generated-code injection tests check PHP payloads; no Rust-specific payload (macro, module trait name, compiler string escaping) | Further test and exclusion review; Operator node tests | fixed in PR #37: Rust payloads in text, strings, keys, attribute names and the template names of include/import/use/embed/block stay in escaped literals and render as PHP (`rust_injection_test.rs`); found T064 |
| T010 | B | `starts with` / `ends with` evaluate the right operand even when PHP short-circuits on a non-string left operand | Mapped source comparison | fixed in PR #13 |
| T011 | B | Legacy `ConditionalExpression` whose test and true arm are the same node evaluates it twice (PHP Elvis evaluates once) | Mapped source comparison | fixed in PR #13 |
| T012 | B | Legacy `NullCoalesceExpression` evaluates `expr2` directly; an undefined strict lookup can error before the fallback | Mapped source comparison | fixed in PR #13 |
| T013 | B | Errors have no `previous`; `guess_line` drops the wrapped exception | Mapped source comparison | fixed in PR #14 |
| T014 | B | `macros` node constructor accepts arbitrary children (PHP rejects them) | Mapped source comparison | fixed in PR #15 |
| T015 | B | `Environment::add_global` has no freeze after load and no `resetGlobals` | Environment test review | fixed in PR #30 |
| T016 | B | Optimizer visitor and `OptimizerExtension` can be built without `check_mode` | Mapped source comparison | fixed in PR #44: `OptimizerNodeVisitor::new()` checks the mode and triggers its deprecations, as the PHP constructor does (no `check_mode()` bypass). The environment checks it at the first parse, as PHP does at initialization. Recorded from PHP (`T016`) |
| T017 | B | Root-node removal by a visitor keeps the old root (PHP cannot) | Mapped source comparison | fixed in PR #45: the parse fails with PHP's `TypeError` (null passed to the next visitor's traversal, or returned by `traverse()`). Recorded from PHP (`T017`) |
| T018 | B | File-extension escaping uses Linux basename rules on every platform | Mapped source comparison | closed: known difference (DECISIONS.md) |
| T019 | B | `flush` emits nothing; display/stream APIs absent; output is one byte buffer | Mapped source comparison | decided (DECISIONS.md): buffered until HTTP needs streaming |
| T020 | E | Integration harness: a pending ID passes on any failure (including a panic), missing pending IDs pass, compile-error path does not compare recorded deprecations (4 fixtures affected) | Integration harness observations | fixed in PR #18 |
| T021 | E | Recorder stores PHP's observed result and does not check it against fixture `--EXPECT--`/`--EXCEPTION--`; invalid fixtures are skipped silently | Integration harness observations | fixed in PR #19 |
| T022 | E | Ported tests that substitute assertions (node representations for object equality, parse for render, buffered for streamed render, containment for exact deprecation sequences) | Further test and exclusion review | fixed in PR #23 |
| T023 | E | Vacuous assertions inherited from upstream (`testForVarOptimizer`, `testIfSandBoxIsDisabledAfterSyntaxError`, syntax-error update test) | Initial test comparisons; Escaper runtime test review | fixed in PR #21 |
| T030 | A | No `BlockChain` | Initial unmapped source review; Block chain test review | fixed in PR #24 |
| T031 | A | No filesystem/chain loader, cache contracts, freshness or runtime source mutation | Cache, loader and profile test review | fixed (PRs #62-#64): loaders ported, compiled templates found through them; cache n/a |
| T032 | A | No runtime loader (factory/container), no attribute-based extension discovery, no `StagingExtension` rules | Initial unmapped source review | decided (DECISIONS.md): metadata at conversion time; Phase 6. Runtime loaders done (factory PR #34, container PR #65); `AttributeExtension` over converter metadata (PR #66). `StagingExtension` rules remain until needed |
| T033 | A | No `render_sandboxed` / sandbox bridge / output-strategy safety | Initial unmapped source review | fixed in PR #34 |
| T034 | A | No profiler | Initial unmapped source review | done (DECISIONS.md): ported 2026-12-09 for twig-bridge |
| T035 | A | `template_from_string` / `createTemplate` only for strings known at build time | Mapped source comparison | decided (DECISIONS.md): build-time only |
| T036 | A | Non-UTF-8 charsets not converted (escaper, `mb_strlen`, random/reverse) | Escaper runtime test review | decided (DECISIONS.md): UTF-8 until needed |
| T037 | A | Closed enums for nodes, parsers, tokens and callables: no custom subclasses, reflection or legacy facades | Expression parser registry source review | decided (DECISIONS.md): excluded |
| T038 | B | Callable argument extractor: when two named arguments normalize to the same key, `original_names` keeps the first spelling (PHP keeps the last); a variadic key or deprecation message can differ | Callable argument extractor | fixed in PR #40: the last spelling is kept, as PHP's array assignment does (recorded from PHP); `CallableArgumentsExtractorTest` ported |
| T039 | B | `ExtensionSet` accepts repeated extension names; PHP rejects duplicate extension classes and additions after initialization | Extension registry and escaper runtime | fixed in PR #32 (duplicates; extensions are fixed when the environment is built, so none can be added after initialization) |
| T040 | B | `Environment::resolve_template` returns a wrapper from another environment without the ownership check PHP `load` does (downstream `unwrap_template` still checks) | Environment lifecycle | fixed in PR #17 |
| T041 | B | Lexer treats `whitespace_line_chars` as a byte set, not PHP's PCRE character class | Remaining large components; parser root/subparse | fixed in PR #47: the option is the class text (default `' \t\0\x0B'` as PHP writes it), compiled once with php-pcre into the bytes it matches; a class that does not compile fails every closing-tag pattern. Recorded from PHP (`T041`); the `preg_match()` warning and a `]` inside the text are README known differences |
| T042 | S | Sandbox string coercion relies on hand-declared `coercion_safe` parameter flags instead of PHP's type reflection; a wrong flag skips the sandbox `__toString` wrap | Callable-parameters and attribute-access | not a bug (PR #16) |
| T043 | B | `filter` on a `Traversable` is eager in Rust (PHP returns a lazy `CallbackFilterIterator`): predicate side effects, errors and infinite iterators differ | Core higher-order filters | fixed in PR #41: `filter` returns a lazy `CallbackFilterIterator` (php2rust-value lazy traversal, compatibility-tools #22); call order recorded from PHP |
| T044 | B | One-element `join` with a distinct final separator returns the element unconverted; PHP coerces it to string | Merge, slice, join, split helpers | fixed in PR #39: the one element goes through join()'s string return type (TypeError for null and arrays), recorded from PHP |
| T045 | B | `slice` of an iterator traverses it fully; PHP uses `LimitIterator` | Merge, slice, join, split helpers | fixed in PR #41: `slice` uses a `LimitIterator`, with PHP's call order and `[]` for its `OutOfBoundsException` |
| T046 | B | `split` negates a negative `i64` limit: `i64::MIN` can overflow | Merge, slice, join, split helpers | fixed in PR #39: `unsigned_abs()`; `i64::MIN` gives an empty list as in PHP |
| T047 | B | `trim` with an explicitly passed default mask drops `Markup` (PHP keeps it), so the result is escaped twice | Core string helpers | fixed in PR #39: a mask identical to the default keeps the Markup |
| T048 | B | Default timezone is read on every call; PHP caches the process default on first use | Date/number configuration | fixed in PR #39: the core extension keeps the default zone of its first use (recorded from PHP) |
| T049 | B | `cycle` traverses a countable `ArrayAccess` first; a non-traversable one is treated as empty (PHP indexes it) | Cycle, random, reverse, shuffle, sort, batch | fixed in PR #39: a countable `ArrayAccess` is indexed with `offsetGet()`; a non-countable one is traversed if `Traversable`, else `count()`'s TypeError |
| T050 | B | Sequence destructuring materializes the whole iterable; PHP stops after the requested count | Include, source, enum, constant, traversal helpers | fixed in PR #41: destructuring stops after the last name (an infinite iterator works); `for`, `in`, `has some`, `find` and the others are lazy too |
| T051 | B | `PHP_EOL` is fixed to LF and the PHP version ID is fixed; a Windows PHP host differs | Include, source, enum, constant, traversal helpers | fixed in PR #41: `PHP_EOL` is the platform's (compatibility-tools #23); `PHP_VERSION_ID` stays the oracle's |
| T052 | B | `php_sprintf` has no `%g`; `sprintf('%g', 1.25)` errors (PHP 8.4 oracle: `1.25`) | Sprintf, round, URL encoding, invoke | fixed in PR #41: `%g`/`%G` with flags (`numeric::format_g`, compatibility-tools #24), recorded from PHP |
| T053 | B | `invoke`/`call_arrow` also accepts some string function names; PHP requires a `Closure` | Sprintf, round, URL encoding, invoke | fixed in PR #39: `invoke` refuses anything but a `Closure` with PHP's TypeError (the deprecated callable strings of the arrow filters stay a known difference) |
| T054 | B | `Node::new` keeps the first of duplicate keys (PHP array keeps the last); `set_node_tag` rejects a second set after tag `0` (PHP truthiness allows it) | Base Node API | fixed in PR #46: `Node::new` keeps a repeated key's first place and last value (nodes and attributes); `set_tag` allows a new tag after `''` or `'0'`. Recorded from PHP (`T054`) |
| T055 | B | Charset normalization: PHP upper-cases the name and keeps an empty string; Rust keeps the casing and maps empty to `UTF-8`; charset cannot change after construction | Environment charset | fixed in PR #38: upper-cased, `UTF8` as `UTF-8`, empty kept (recorded from PHP); `set_charset()` reaches the escaper until its first use |
| T056 | B | `TemplateWrapper::of` drops the embedded-template index, so unwrapping an embedded template loads the main template | TemplateWrapper | fixed in PR #38: a template keeps its embedded index, so its wrapper unwraps to it |
| T057 | B | Escaper returns an empty string for null before calling a custom escaper; PHP passes null to it (oracle: `**ISO-8859-1`) | Custom-escaper provider | fixed in PR #39: a non-string reaches a custom escaper (as its string); `EscaperRuntimeTest::testCustomEscaper` ported |
| T058 | E | Stale runtime comments say sandbox support and `convert_encoding` are unported though the code has them | Core getAttribute comparison | fixed in PR #20 |
| T059 | B | `get_attribute` has no explicit rejection of `Twig\Template` objects and no DateTime `date`/`timezone`/`timezone_type` properties; reachability depends on `PhpObject` adapters | Core getAttribute comparison | checked in PR #39: `date`, `timezone` and `timezone_type` of a DateTime render as in PHP; no template value is a `Twig\Template` (templates are wrappers or names), so the rejection has nothing to reject |
| T060 | A | PHP warnings (`E_WARNING`) have no Rust channel: printing an array writes `Array` silently, so an error handler that turns "Array to string conversion" into an exception (`TemplateTest::testPrintingANonStringReportsTheErrorAtThePrintLocation`, `array` data set) never fires | Core template execution | fixed in PR #31 |
| T061 | A | A `php_value` property read (`PhpObject::property`) cannot throw, so an exception from a magic `__isset()`/`__get()` cannot reach `getAttribute()` (`TemplateTest::testGetAttributeExceptions`, `magic_exception` data set) | Core template execution | fixed in PR #31 |
| T062 | B | `getAttribute()` listed `__invoke` for a `Closure` but called nothing and gave null; PHP calls the closure (`TemplateTest::getGetAttributeTests`) | Core template execution | fixed in PR #28 |
| T063 | S | Sandboxed `getAttribute()` checked a custom `ArrayAccess` offset as a string, so allowing the property `string` let a `Stringable` key reach `offsetExists()`/`offsetGet()`; PHP's policy compares strictly and allows only string offsets (`TemplateTest::testSandboxDoesNotAuthorizeStringPropertyForArrayAccessObjectKey`) | Core template execution | fixed in PR #29 |
| T064 | S | The module header `/* name */` neutralised `*/` but not `/*`; Rust block comments nest, so a template name with `/*` left the comment open and broke the generated Rust (no code could be injected: `*/` is still replaced) | Rust-specific injection review (T006) | fixed in PR #37 |
| T065 | B | Undefined filter, function, test and tag callbacks returned only an `Option`; a PHP callback may throw (Symfony's `UndefinedCallableHandler` throws a `SyntaxError`) and the parse ends with it, while `guard` takes a `SyntaxError` as not defined (`GuardTokenParserTest::testUndefinedHandlers`) | Phase 5 pending tests | fixed in PR #55: the callbacks return `Result<Option<_>, Error>` and the lookups return the error |
| T066 | B | `??` or `default` over a null-safe access (`foo?.bar ?? "qux"`) compiled to Rust that did not build: the operand is compiled twice and the second copy read the null-safe variable outside the block that declared it (`ExpressionParserTest::getTestsForNullSafeOperator`) | Phase 5 pending tests | fixed in PR #61: the outermost expression declares its null-safe variables, as PHP's function variables are shared by both copies |

## Phases

Each phase lands as small PRs that pass `python scripts/port_check.py`.
Every fix starts with a test that fails, recorded from PHP where PHP can
show the behavior.

### Phase 1: security and evaluation-order fixes

1. T001: port `BlockChainTest::testImportedMacroNamespacesObserveSandboxPolicyChanges` in a form that does not need `BlockChain` (policy change after a warmed import), then add the policy check in `get_declared`/`call`.
2. T002: test a custom escaper callable on `EscapeFilter`, then honor `template_escaper`.
3. T010, T011, T012: one differential test each with a side-effecting or throwing operand; then fix the compiler output.
4. T013: add `previous` to the error type and keep the wrapped error in `guess_line`; port the error tests that check previous-exception identity.
5. T014: reject invalid children in the `macros` constructor.
6. T042: check every `coercion_safe` flag against the PHP parameter types it replaces; add a sandbox test for each wrong flag before fixing it.
7. T040: add a cross-environment `resolve_template` test, then check ownership there as PHP `load` does.

### Phase 2: make the evidence trustworthy

1. T020: the harness checks that each pending ID ran and failed for its recorded reason, and compares deprecations on the compile-error path.
2. T021: the recorder checks PHP's result against the fixture declarations and fails on invalid fixtures; compare the record inventory with all upstream fixtures on each run.
3. T022, T023: replace substituted or vacuous assertions with non-vacuous ones where Rust can express them; record the remaining ones as known limits in the ledger.
4. T058: correct the stale runtime comments so they stop reading as evidence of absence.

### Phase 3: boundary decisions (decided 2026-12-03)

Decide for each item whether the port supports it, emulates it at build
time, or excludes it. Excluded items become `n/a` rows with the reason,
so they stop counting as pending. Daniel accepted every proposal on
2026-12-03; `DECISIONS.md` records each decision, its ledger
consequences and the other options for a future refactor.

| Item | Proposal | Status |
| --- | --- | --- |
| T035 runtime string templates | Keep build-time only (decided 26 Nov); revisit when an application needs it | decided |
| T037 custom node/parser subclasses, reflection, legacy facades | Exclude; extension authors register typed Rust items | decided |
| T032 attribute discovery | Generate the metadata at conversion time | decided |
| T031 filesystem loader and cache | Support a build-time resolver with the same path-confinement and missing-template rules; exclude PHP bytecode cache | decided |
| T036 non-UTF-8 charsets | Support through an existing encoding crate (for example `encoding_rs`) if an application needs it; else exclude | decided |
| T019 streaming/flush | Support a streaming render API if Symfony's HTTP layer needs it | decided |
| T034 profiler | Port when the Symfony web profiler is ported; ported early for twig-bridge (2026-12-09) | done |

### Phase 4: core template execution

1. T030 `BlockChain` with its 44 tests, then the 29 `TemplateTest`, 11 wrapper, 17 `CallMacroTest` and 4 macro tests (done: PRs #24–#29).
2. T015 environment globals freeze and reset, and the other 27 environment tests (done: PRs #30, #32; 12 cache and class-name tests n/a by T031/T037, runtime loader and filesystem loader tests in Phase 6).
3. T003 sandbox state-change, bridge (T033) and deprecation tests, with invocation counters and pre-warmed templates.
4. T004, T005, T006: recursive-array, legacy-wrapper and Rust-specific injection regressions.
5. T056, T055: wrapper embedded index and charset normalization.
6. Core helper differences, each with a PHP-oracle test first: T043, T044, T045, T046, T047, T048, T049, T050, T051, T052, T053, T057, T059.

### Phase 5: compiler, nodes and extensions

The 120 compiler/node and 58 extension/runtime pending tests. Translate
the 47 inherited `NodeTestCase::testCompile` cases to Rust-output or
behavior checks; do not copy PHP expected source (the 136 provider cases
and their proposed checks are in `parity/node-compile-cases.tsv`). Fix
T016, T017, T018, T038, T039, T041 and T054 here.

Progress: PR #42 translates 42 of the 47 `testCompile` methods, as renders checked against PHP (`tests/node_compile/`, the `node_compile*` findings sets). PR #43 translates the filter, function, test and `GetAttr` cases, so all 47 are translated. PR #48 ports the expression node constructor tests (27). PR #49 ports the statement node constructor tests (21), so no `tests/Node/` test is pending. PR #50 ports 17 `CoreTest` helper tests. PR #51 ports the 18 remaining `EscaperRuntimeTest` tests. PR #52 ports 9 array-loader `ErrorTest` tests. PR #53 ports the `TokenStreamTest` and `SourceTest` tests (4). PR #54 ports `DeprecationCollector` with its test. PR #55 lets undefined-callable callbacks return errors and ports `GuardTokenParserTest`. PR #56 ports four tests that render (block documentation, string loader, `streamBlock()` globals). PR #57 ports `DeprecatedCallableInfoTest` (2) and classifies `CallableParametersTest` and `CompilerTest` (4 n/a). PR #58 ports the two escaper node visitor tests and classifies the five `Extension/EscaperTest` tests (n/a: T037, T031). PR #59 ports `TemplateEscapeStrategyTest` (5). PR #60 ports four `ExpressionParserTest` compile tests. PR #61 ports the four `ExpressionParserTest` tests that render and fixes T066.

### Phase 6: loaders, runtime loader, profiler

Implement what Phase 3 decided for T031, T032 and T034 (`DECISIONS.md`),
with their 25 loader, 8 attribute-extension, 4 runtime-loader and 16
profiler tests. The 25 cache tests are `n/a` (T031).

Progress: PR #62 ports `LoaderInterface`, `ArrayLoader` and `ChainLoader` with 13 tests. PR #63 ports `FilesystemLoader` (9 tests, 1 n/a). PR #64 adds `CompiledLoader` (compiled templates found through a source loader's cache key) and ports the 6 tests that render through a `FilesystemLoader`; all 25 loader tests are done (24 ported, 1 n/a). PR #65 ports `ContainerRuntimeLoader` and the 4 runtime-loader tests. PR #66 ports `AttributeExtension` over converter metadata (6 tests, 2 n/a).

### Phase 7: extra packages

Crates in this repository's `extra/<name>-extra/`, as in upstream's
`extra/` (`php2rust-twig-<name>-extra`), in the order an application
needs them: markdown, html, string, intl, then cache, CSS inliner, inky
and the extra bundle. Port each package's tests and fixtures
with it; check the safety boundaries the audit lists (Markdown and CSS
output stay unsafe in JavaScript context, HTML attribute escaping and
merge rules, bounded Intl formatter caches).

Progress: `php2rust-twig-markdown-extra` ports markdown-extra (5 tests, 1 n/a)
with `CommonMark` from pulldown-cmark, and league/html-to-markdown 5.1.1
for `html_to_markdown` (all 91 filter vectors), ported here first and
moved with its history to php2rust/thephpleague--html-to-markdown-rs
(HtmlConverterTest 33 of 34 with all 199 recorded calls equal, CoerceTest
2), on php2rust-dom-html (compatibility-tools, libxml2 2.9.14's HTML
parser).
`php2rust-twig-html-extra` ports html-extra (13 tests, 1 n/a; 113 edge-case
templates recorded from PHP, 1 known MIME-type difference) with
symfony-rs's symfony-mime for `data_uri`.
`php2rust-twig-string-extra` ports string-extra (IntegrationTest's 8
fixtures and 137 edge-case templates recorded from PHP) with the
symfony-string port of php2rust/symfony--symfony-rs. `slug`, `ascii()` and
the `locale*()` methods throw: they need ICU's transliterators and locale
case mappings. Follow-up: an `AsciiSlugger` (and those methods) on ICU4X
(`icu_casemap`, and the transliterators of `icu_experimental` once they
cover `Any-Latin; Latin-ASCII`), in symfony-string, then enable `slug`
here.
`php2rust-twig-inky-extra` ports inky-extra (3 tests, 1 n/a; 21
edge-case templates recorded from PHP) with lorenzo/pinky, ported here
first (38 tests; 199 edge inputs), with pinky's stylesheets as Rust
transforms over php2rust-dom-html, and moved with its history to
php2rust/lorenzo--pinky-rs. That crate, libxml2 2.9.14's HTML parser and
serializer, was written here, spent a short time in compatibility-tools
(#25), was `ext/dom` beside the extras, and is now in compatibility-tools
again (compatibility-tools#32, with byte attribute values in #33), since
css-to-inline-styles uses it too.
For intl-extra, `ext/intl` (php2rust-ext-intl) ports PHP's
`IntlDateFormatter` on ICU4X 2.3 (CLDR 48, the CLDR of ICU 78.3), with
ICU's style patterns, day periods, quarters and GMT formats recorded per
locale from PHP on ICU 78.3 (`oracle/icu78.Dockerfile`); every recorded
case it formats is equal (about 58,000), and what it refuses is listed in
its README. `php2rust-twig-intl-extra` ports intl-extra's `format_datetime`,
`format_date` and `format_time` on it (`format_date_ICU72.test` and 55
edge-case templates recorded on ICU 78.3); its name filters and
functions wait for the display-names decision, and its number filters
for `NumberFormatter` on `icu_decimal` and `icu_experimental` (spellout,
ordinal, duration and scientific refused), which is next.

### Phase 8: close out

Re-run every upstream-mapped test and the PHP oracle, reconcile each
pending and n/a row, and update `README.md` "Known differences".
