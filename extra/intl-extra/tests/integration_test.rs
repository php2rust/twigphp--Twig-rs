//! Tests/IntegrationTest.php of twig/intl-extra v3.32.1
//! (`Twig\Test\IntegrationTestCase` over Tests/Fixtures): every case whose
//! `--CONDITION--` holds on PHP 8.4 and ICU 78.3, compiled by build.rs,
//! rendered and compared with what PHP rendered (`data/intl_extra.json`,
//! whose recorder also checks PHP's output against `--EXPECT--` and
//! `--EXCEPTION--`). The package has no `.legacy.test` fixture, so
//! `testLegacyIntegration` has no case.
//!
//! The recording's "templates" are edge cases of the date filters (date
//! inputs, styles, patterns, time zones, calendars, locales, errors,
//! escaping), rendered the same way.
//!
//! A case this port refuses (a filter it does not have yet, or what
//! ext/intl refuses) is counted, not compared: docs/differences.md.
//!
//! Upstream: twig/intl-extra Tests/IntegrationTest.php

use std::env;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use serde_json::Value as Json;
use twig::loader::CompiledEntry;

use crate::generated::{FIXTURES, TEMPLATES};
use crate::{data, environment, error_text, text, without_php_call_site};

/// The texts of this port's refusals (and compatibility-tools' `date`'s), lower case.
const REFUSALS: [&str; 2] = ["is not available yet", "not supported by this port"];

/// Templates whose output differs from PHP's (docs/differences.md):
/// compatibility-tools' `date` does not know the `GMT+hh:mm` zone names
/// PHP's `DateTimeZone` accepts.
const KNOWN_DIFFERENCES: &[&str] =
    &["{{ '2019-08-07 23:39:12'|format_datetime('short', 'full', timezone='GMT+03:00') }}"];

/// A fixture's `--DATA--`: arrays and strings.
fn php_value(json: &Json) -> Value {
    match json {
        Json::Array(list) => Value::Array(PhpArray::list(list.iter().map(php_value))),
        Json::Object(_) => Value::Array(context(json)),
        Json::String(text) => Value::from(text.as_str()),
        other => panic!("not in a fixture yet: {other}"),
    }
}

/// The variables of a fixture's `--DATA--`.
fn context(data: &Json) -> PhpArray {
    let mut context = PhpArray::new();
    for (name, value) in data.as_object().into_iter().flatten() {
        context.insert(name.as_str(), php_value(value));
    }
    context
}

/// What each case renders against what PHP rendered: the refused cases
/// and the differences.
fn differences(
    cases: &[Json],
    compiled: &[Result<&'static [CompiledEntry], &'static [u8]>],
    id: impl Fn(&Json) -> String,
) -> (Vec<String>, Vec<String>) {
    assert_eq!(cases.len(), compiled.len());
    let (mut refused, mut failures) = (Vec::new(), Vec::new());
    for (case, compiled) in cases.iter().zip(compiled) {
        let expected = case.get("output").map_or_else(
            || without_php_call_site(&text(&case["error"])),
            |o| text(o).trim_matches(|c| c == '\n' || c == ' ').to_owned(),
        );
        let got = match compiled {
            Err(e) => String::from_utf8_lossy(e).into_owned(),
            Ok(templates) => {
                match environment(templates).render(b"index.twig", context(&case["data"])) {
                    Ok(out) => String::from_utf8_lossy(&out)
                        .trim_matches(|c| c == '\n' || c == ' ')
                        .to_owned(),
                    Err(e) => error_text(&e),
                }
            }
        };
        if got == expected {
            continue;
        }
        let line = format!(
            "{}\n  expected: {expected:?}\n  got:      {got:?}",
            id(case)
        );
        if REFUSALS.iter().any(|r| got.to_lowercase().contains(r)) {
            refused.push(line);
        } else {
            failures.push(line);
        }
    }
    (refused, failures)
}

fn report(name: &str, total: usize, refused: &[String], failures: &[String]) {
    eprintln!(
        "{name}: {} equal, {} refused, {} differ",
        total - refused.len() - failures.len(),
        refused.len(),
        failures.len()
    );
    if env::var_os("REFUSED").is_some() {
        for r in refused {
            eprintln!("  refused: {}", r.lines().next().unwrap_or_default());
        }
    }
}

#[test]
fn testIntegration() {
    let data = data();
    let cases = data["fixtures"].as_array().unwrap();
    let (refused, failures) = differences(cases, FIXTURES, |case| {
        format!("{} #{}", case["file"].as_str().unwrap(), case["case"])
    });
    report("fixtures", cases.len(), &refused, &failures);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn edge_case_templates_render_as_in_php() {
    let data = data();
    let cases = data["templates"].as_array().unwrap();
    let (refused, failures) = differences(cases, TEMPLATES, |case| text(&case["template"]));
    report("templates", cases.len(), &refused, &failures);
    let (known, failures): (Vec<_>, Vec<_>) = failures
        .into_iter()
        .partition(|f| KNOWN_DIFFERENCES.iter().any(|k| f.starts_with(k)));
    assert_eq!(
        KNOWN_DIFFERENCES.len(),
        known.len(),
        "a known difference is gone: update README.md"
    );
    assert!(
        failures.is_empty(),
        "{} differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
