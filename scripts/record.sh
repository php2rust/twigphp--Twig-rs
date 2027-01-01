#!/usr/bin/env bash
# Record test vectors from real PHP and twig/twig (the oracle in oracle/,
# Docker) into the packages' tests/data/.
#
#   scripts/record.sh twig-lexer               tests/data/lexer.json (Twig\Lexer on the upstream fixtures and lexer_extra.json)
#   scripts/record.sh twig-parser              tests/data/parser.json, parser_visitors.json and parser_sandbox.json (parser trees without and with the node visitors, and with the sandbox visitor)
#   scripts/record.sh twig-integration         tests/integration/tests/data/integration.json (the integration fixtures run by real Twig)
#   scripts/record.sh twig-callable-parameters tests/data/callable_parameters.json (the sandbox's view of the core callables' parameters)
#   scripts/record.sh twig-constants           tests/data/constants.json (the PHP constants the constant function knows by itself)
#   scripts/record.sh twig-findings            tests/integration/tests/data/findings.json (Twig's behavior in the scenarios of the PLAN.md findings)
#   scripts/record.sh twig-string-templates    tests/integration/tests/data/string_templates_results.json (Twig with templates that are strings known at run time)
#   scripts/record.sh twig-extension-api       tests/integration/tests/data/extension_api.json (a third-party extension's tags, statement nodes, embedded templates and Lexer subclass)
#   scripts/record.sh twig-staging-extension   tests/data/staging_extension.json (filters, functions, tests, tags and node visitors added to the Environment: StagingExtension)
#   scripts/record.sh twig-profiler            tests/integration/tests/data/profiler.json (the profile trees of renderings with ProfilerExtension)
#   scripts/record.sh twig-league-commonmark   extra/markdown-extra/tests/data/league_commonmark.json (league/commonmark's CommonMarkConverter, with and without StrikethroughExtension; the php-kernel service)
#   scripts/record.sh twig-markdown-extra      extra/markdown-extra/tests/data/markdown_extra.json (league/html-to-markdown's HtmlConverterTest, MarkdownExtension::htmlToMarkdown() and the markdown-extra fixtures)
#   scripts/record.sh twig-html-extra          extra/html-extra/tests/data/html_extra.json (the html-extra test providers, edge-case templates and fixtures)
#   scripts/record.sh twig-intl-extra          extra/intl-extra/tests/data/intl_extra.json (edge-case templates of the date filters and the intl-extra fixtures, on ICU 78.3)
#   scripts/record.sh twig-string-extra        extra/string-extra/tests/data/string_extra.json (the string classes' methods, edge-case templates and the string-extra fixtures)
#   scripts/record.sh twig-extra-bundle        extra/twig-extra-bundle/tests/data/extra_bundle.json (the Extensions catalog and the MissingExtensionSuggestor callbacks)
#   scripts/record.sh twig-extra-bundle-di     extra/twig-extra-bundle/tests/data/extra_bundle_di.json (TwigExtraExtension's processed config and the services it loads, by installed packages and config)
#   scripts/record.sh twig-extra-bundle-passes extra/twig-extra-bundle/tests/data/extra_bundle_passes.json (MissingExtensionSuggestorPass and TwigCachePoolPass on containers of several shapes)
#   scripts/record.sh twig-extra-bundle-kernel extra/twig-extra-bundle/tests/data/cache_kernel.json (the classes and cache pools of TwigCachePoolPassTest's CacheKernel, on oracle/kernel's vendor/)
#   scripts/record.sh twig-extra-bundle-integration  extra/twig-extra-bundle/tests/data/integration_kernel.json (extra-bundle's IntegrationTest kernel: classes, the rendered template, the services instantiated; the php-kernel service)
#   scripts/record.sh twig-inky-extra          extra/inky-extra/tests/data/inky_extra.json (lorenzo/pinky's tests, edge-case inputs and templates, and the inky-extra fixtures)
#   scripts/record.sh twig-cache-extra         extra/cache-extra/tests/data/cache_extra.json (FunctionalTest's templates, edge-case templates and the cache-extra fixtures, over symfony/cache's ArrayAdapter)
#   scripts/record.sh twig-cssinliner-extra    extra/cssinliner-extra/tests/data/cssinliner_extra.json (edge-case templates of the inline_css filter and the cssinliner-extra fixtures)
#   scripts/record.sh iconv                    ext/iconv/tests/data/iconv.json (iconv() between UTF-8 and the charsets of ext/iconv, glibc's iconv in the oracle)
#   scripts/record.sh intl-number              ext/intl/tests/data/number.json (NumberFormatter on ICU 78.3: every locale's patterns, symbols and currency symbols, a corpus, attributes, types, errors)
#   scripts/record.sh intl-getters             ext/intl/tests/data/getters.json (NumberFormatter's and IntlDateFormatter's getters and setters, IntlCalendar, on ICU 78.3: what intl-extra reads from its prototypes)
#   scripts/record.sh intl-date                ext/intl/tests/data/date.json (IntlDateFormatter on ICU 78.3: every locale's style patterns, a pattern corpus, time zones, inputs, errors)
#   scripts/record.sh all
#
# Run scripts/fetch-upstream.sh first: the recorders load twig/twig and
# symfony/deprecation-contracts from upstream/.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
export MSYS_NO_PATHCONV=1

if [[ ! -d upstream/twig/twig || ! -d upstream/symfony/deprecation-contracts ]]; then
    echo "upstream/ is not fetched: run scripts/fetch-upstream.sh" >&2
    exit 1
fi

# Build the oracle image first, with its log on stderr, so that the
# build log does not go into a recorder's JSON output.
docker compose -f oracle/compose.yaml build php >&2
oracle() { docker compose -f oracle/compose.yaml run --rm -T "${service:-php}" "$@"; }

# record OUT RECORDER [ARG...]: run RECORDER, check that it wrote JSON, move it to OUT.
record() {
    local out=$1 tmp
    shift
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle "oracle/recorders/$@" > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))), "entries")' "$tmp"
    mv "$tmp" "$out"
    echo "written to $out"
}

# The Composer install of oracle/kernel/composer.json, made in
# upstream/kernel-vendor/ with the composer:2 image on first use.
kernel_install() {
    local dir=upstream/kernel-vendor mount=$root
    cmp -s oracle/kernel/composer.json "$dir/composer.json" && [[ -f $dir/vendor/autoload.php ]] && return 0
    mkdir -p "$dir"
    cp oracle/kernel/composer.json "$dir/composer.json"
    command -v cygpath > /dev/null && mount=$(cygpath -m "$root")
    docker run --rm -v "$mount/$dir:/app" -w /app composer:2 \
        update --no-interaction --no-dev --ignore-platform-reqs >&2
}

twig=tests/data
integration=tests/integration/tests/data

twig_lexer() { record "$twig/lexer.json" twig_lexer.php; }
twig_parser() {
    record "$twig/parser.json" twig_parser.php plain
    record "$twig/parser_visitors.json" twig_parser.php visitors
    record "$twig/parser_sandbox.json" twig_parser.php sandbox
}
twig_integration() { record "$integration/integration.json" twig_integration.php; }
twig_callable_parameters() { record "$twig/callable_parameters.json" twig_callable_parameters.php; }
twig_constants() { record "$twig/constants.json" twig_constants.php; }
twig_extension_api() { record "$integration/extension_api.json" twig_extension_api.php; }
twig_staging_extension() { record "$twig/staging_extension.json" twig_staging_extension.php; }
twig_findings() { record "$integration/findings.json" twig_findings.php; }
twig_string_templates() { record "$integration/string_templates_results.json" twig_string_templates.php; }
twig_profiler() { record "$integration/profiler.json" twig_profiler.php; }
twig_markdown_extra() { record extra/markdown-extra/tests/data/markdown_extra.json twig_markdown_extra.php; }
twig_league_commonmark() { kernel_install && service=php-kernel record extra/markdown-extra/tests/data/league_commonmark.json twig_league_commonmark.php; }
twig_html_extra() { record extra/html-extra/tests/data/html_extra.json twig_html_extra.php; }
twig_intl_extra() { docker compose -f oracle/compose.yaml build php-icu78 >&2 && service=php-icu78 record extra/intl-extra/tests/data/intl_extra.json twig_intl_extra.php; }
twig_string_extra() { record extra/string-extra/tests/data/string_extra.json twig_string_extra.php; }
twig_extra_bundle() { record extra/twig-extra-bundle/tests/data/extra_bundle.json twig_extra_bundle.php; }
twig_extra_bundle_di() { record extra/twig-extra-bundle/tests/data/extra_bundle_di.json twig_extra_bundle_di.php; }
twig_extra_bundle_passes() { record extra/twig-extra-bundle/tests/data/extra_bundle_passes.json twig_extra_bundle_passes.php; }
twig_extra_bundle_integration() { kernel_install && service=php-kernel record extra/twig-extra-bundle/tests/data/integration_kernel.json twig_extra_bundle_integration.php; }
twig_extra_bundle_kernel() { kernel_install && service=php-kernel record extra/twig-extra-bundle/tests/data/cache_kernel.json twig_extra_bundle_kernel.php; }
twig_inky_extra() { record extra/inky-extra/tests/data/inky_extra.json twig_inky_extra.php; }
twig_cssinliner_extra() { record extra/cssinliner-extra/tests/data/cssinliner_extra.json twig_cssinliner_extra.php; }
twig_cache_extra() { record extra/cache-extra/tests/data/cache_extra.json twig_cache_extra.php; }
php_iconv() { record ext/iconv/tests/data/iconv.json iconv.php; }
# ext/intl's answers come from PHP on ICU 78.3 (oracle/icu78.Dockerfile),
# the ICU whose CLDR (48) the ICU4X crates ship.
intl_number() {
    docker compose -f oracle/compose.yaml build php-icu78 >&2
    service=php-icu78 record ext/intl/tests/data/number.json intl_number.php
}

intl_getters() {
    docker compose -f oracle/compose.yaml build php-icu78 >&2
    service=php-icu78 record ext/intl/tests/data/getters.json intl_getters.php
}

intl_date() {
    docker compose -f oracle/compose.yaml build php-icu78 >&2
    service=php-icu78 record ext/intl/tests/data/date.json intl_date.php
}

case "${1:-}" in
    twig-lexer) twig_lexer ;;
    twig-parser) twig_parser ;;
    twig-integration) twig_integration ;;
    twig-callable-parameters) twig_callable_parameters ;;
    twig-constants) twig_constants ;;
    twig-findings) twig_findings ;;
    twig-string-templates) twig_string_templates ;;
    twig-extension-api) twig_extension_api ;;
    twig-staging-extension) twig_staging_extension ;;
    twig-profiler) twig_profiler ;;
    twig-markdown-extra) twig_markdown_extra ;;
    twig-league-commonmark) twig_league_commonmark ;;
    twig-html-extra) twig_html_extra ;;
    twig-intl-extra) twig_intl_extra ;;
    twig-string-extra) twig_string_extra ;;
    twig-extra-bundle) twig_extra_bundle ;;
    twig-extra-bundle-di) twig_extra_bundle_di ;;
    twig-extra-bundle-passes) twig_extra_bundle_passes ;;
    twig-extra-bundle-kernel) twig_extra_bundle_kernel ;;
    twig-extra-bundle-integration) twig_extra_bundle_integration ;;
    twig-inky-extra) twig_inky_extra ;;
    twig-cache-extra) twig_cache_extra ;;
    twig-cssinliner-extra) twig_cssinliner_extra ;;
    iconv) php_iconv ;;
    intl-date) intl_date ;;
    intl-number) intl_number ;;
    intl-getters) intl_getters ;;
    all) twig_lexer; twig_parser; twig_integration; twig_callable_parameters; twig_constants; twig_findings; twig_string_templates; twig_extension_api; twig_staging_extension; twig_profiler; twig_markdown_extra; twig_league_commonmark; twig_html_extra; twig_string_extra; twig_extra_bundle; twig_extra_bundle_di; twig_extra_bundle_passes; twig_extra_bundle_kernel; twig_extra_bundle_integration; twig_intl_extra; twig_inky_extra; twig_cache_extra; twig_cssinliner_extra; php_iconv; intl_date; intl_number; intl_getters ;;
    *) echo "usage: scripts/record.sh twig-lexer|twig-parser|twig-integration|twig-callable-parameters|twig-constants|twig-findings|twig-string-templates|twig-extension-api|twig-staging-extension|twig-profiler|twig-markdown-extra|twig-league-commonmark|twig-html-extra|twig-string-extra|twig-extra-bundle|twig-extra-bundle-integration|twig-intl-extra|twig-inky-extra|twig-cache-extra|twig-cssinliner-extra|iconv|intl-date|intl-number|intl-getters|all" >&2; exit 2 ;;
esac
