# Instructions for agents

This repository ports twig/twig to Rust, behaviour for behaviour.
Templates are compiled to Rust ahead of time; the runtime runs them.
Strings that are known only at run time go through `src/interpreter/`: a
change of a node in `src/compiler.rs` needs the same change there.

## Per-file loop

1. Port one PHP file at a time. Read the whole file and its tests first.
   Each Rust module's first doc lines name the PHP file it ports
   (`//! Upstream: twig/twig src/X.php`); `scripts/sources.sh` builds
   `parity/sources.tsv` from those lines. Then run
   `python scripts/classes.py sync`.
2. Port the upstream tests in the same change, with the same names and
   assertions, and mark them `ported` in `parity/twig/twig.tsv`. Record
   vectors from real PHP for what tests leave open (a recorder in
   `oracle/recorders/`, a target in `scripts/record.sh`).
3. Update the crate README's contract table, and `docs/differences.md` for
   any behaviour that cannot be kept. Nothing outside
   the contract table is claimed.

## Rules

- No PHP source code (php-src) in this repository. twig/twig's source and
  tests (BSD-3-Clause) are the specification. PHP's own behaviour belongs
  in php2rust/compatibility-tools (`php2rs_compatibility_tools::value` and the other crates),
  learned from the oracle, when more than one repository's packages use
  it; otherwise it stays here, in the package that uses it or, for
  several packages of this repository, in a crate beside them (`ext/`).
- `ext/` holds such crates: `ext/iconv` (php2rs-ext-iconv, from
  compatibility-tools with its history) and `ext/intl`. `php2rs_compatibility_tools::dom_html`
  (libxml2 2.9.14's HTML parser and serializer, by the owner's exception
  for libxml2 sources) moved to compatibility-tools on 4 December 2026,
  since css-to-inline-styles uses it too; no crate here takes code from
  libxml2 or another C library.
- Copy behaviour, not style. Use upstream's message texts; never reword
  one. If PHP's behaviour cannot be kept, stop and ask the owner.
- No `unsafe`. No `unwrap`/`expect` on anything from a template, a file or
  the user.
- Build scripts and binaries that recurse deeply (the parser, the
  compiler) run on a spawned thread with a large stack: Windows gives the
  main thread 1 MB. Check with `ulimit -s 1024`.
- Avoid file names that Windows reserves (`nul`, `con`, `aux`, ...).
- Keep `publish = false` until the owner decides to publish.
- Run `python scripts/port_check.py` before a push: `cargo +nightly fmt
  --check`, clippy `-D warnings`, `cargo test --workspace --all-features`,
  the script tests and the sources, parity and classes checks (it reuses
  `dev_check.py full`). There is no hosted CI; do not add GitHub workflows.
- Small commits named after the PHP file or the area.
- Keep the BSD-3-Clause licence and the Twig Team's copyright line. No
  wording that suggests the Twig Team or Symfony endorses this work.

## Audit and remaining work

Before continuing the port, consult `PLAN.md` and `AUDIT.md`. The core
upstream test ledger is `parity/twig/twig.tsv`; assertion comparisons are
in `parity/ported-test-audit.tsv`, excluded-test reasons in
`parity/na-test-audit.tsv`, pending-test inventory in
`parity/pending-test-audit.tsv`, preliminary capability classifications in `parity/pending-classification.tsv`, per-method source cues in `parity/pending-assertion-index.tsv`, and unmapped core source review in
`parity/source-audit.tsv`. Core runtime method locations are in `parity/core-method-audit.tsv`; environment and wrapper API comparisons are in `parity/environment-method-audit.tsv` and `parity/wrapper-method-audit.tsv`. Mapped-source review progress is in
`parity/mapped-source-audit.tsv`. Inherited compiler-test behavioral translations and provider cases are in `parity/node-compile-audit.tsv` and `parity/node-compile-cases.tsv`. Fixture exclusions are in
`parity/fixture-audit.tsv`. Extra-package source inventory is in `parity/extra-source-audit.tsv`. Extra-package test mappings are in `parity/extra-test-audit.tsv` and `parity/monorepo-extra-test-audit.tsv`. Extra-package fixtures are inventoried in
`parity/extra-fixture-audit.tsv`; packages have separate parity ledgers.
The audit is unfinished: an inventoried or reviewed row is not proof of
behavioral parity. Preserve upstream assertions and record unresolved
limits and validation evidence when implementing each feature.

Reuse the checkout's existing `target/` and incremental cache; do not
create a fresh target directory for routine checks. Clean non-reusable
build output when finished and ask the owner before creating a worktree.

## Binary files

Never add or commit binary files. No exceptions.

This rule covers all tracked files, including executables, libraries, build
output, archives, databases, raster images, fonts, media, and test fixtures.
Use text SVG source for icons. Generate binary test data from source during
tests and keep the generated files ignored. Do not use Git LFS or encode a
binary file merely to bypass this rule.

The rule applies to repository contents. Local builds and tests may create
ignored binary output; never stage or commit that output.

