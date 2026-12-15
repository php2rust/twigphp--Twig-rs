//! Tests/IntegrationTest.php of twig/string-extra at twig/twig
//! 8c737079b726af72ff8ef3c595be9f6a810ea1ef (`Twig\Test\IntegrationTestCase`
//! over Tests/Fixtures): every case, compiled by build.rs, rendered and
//! compared with what PHP rendered (`data/string_extra.json`, whose
//! recorder also checks PHP's output against `--EXPECT--` and
//! `--EXCEPTION--`). The package has no `.legacy.test` fixture, so
//! `testLegacyIntegration` has no case.
//!
//! The recording's "templates" are edge cases of every filter and of the
//! string objects' methods (argument types, errors, escaping), rendered
//! the same way.
//!
//! Upstream: twig/string-extra extra/string-extra/Tests/IntegrationTest.php

use php_value::PhpArray;
use serde_json::Value as Json;
use twig::loader::CompiledEntry;

use crate::generated::{FIXTURES, TEMPLATES};
use crate::{data, environment, error_text, text, without_php_call_site};

/// What each case renders against what PHP rendered: the differences.
fn differences(
    cases: &[Json],
    compiled: &[Result<&'static [CompiledEntry], &'static [u8]>],
    id: impl Fn(&Json) -> String,
) -> Vec<String> {
    assert_eq!(cases.len(), compiled.len());
    let mut failures = Vec::new();
    for (case, compiled) in cases.iter().zip(compiled) {
        let expected = case.get("output").map_or_else(
            || without_php_call_site(&text(&case["error"])),
            |o| text(o).trim_matches(|c| c == '\n' || c == ' ').to_owned(),
        );
        let got = match compiled {
            Err(e) => String::from_utf8_lossy(e).into_owned(),
            Ok(templates) => match environment(templates).render(b"index.twig", PhpArray::new()) {
                Ok(out) => String::from_utf8_lossy(&out)
                    .trim_matches(|c| c == '\n' || c == ' ')
                    .to_owned(),
                Err(e) => error_text(&e),
            },
        };
        if got != expected {
            failures.push(format!(
                "{}\n  expected: {expected:?}\n  got:      {got:?}",
                id(case)
            ));
        }
    }
    failures
}

/// The fixtures whose output differs from PHP's (README.md, "Known
/// differences"): `slug` needs ICU's transliterators.
const KNOWN_FIXTURE_DIFFERENCES: &[&str] = &["slug.test #0"];

#[test]
fn testIntegration() {
    let data = data();
    let failures = differences(data["fixtures"].as_array().unwrap(), FIXTURES, |case| {
        format!("{} #{}", case["file"].as_str().unwrap(), case["case"])
    });
    let (known, failures): (Vec<_>, Vec<_>) = failures.into_iter().partition(|f| {
        KNOWN_FIXTURE_DIFFERENCES
            .iter()
            .any(|k| f.starts_with(&format!("{k}\n")))
    });
    assert_eq!(
        KNOWN_FIXTURE_DIFFERENCES.len(),
        known.len(),
        "a known difference is gone: update README.md"
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Templates whose output differs from PHP's (README.md, "Known
/// differences"): what needs ICU's transliterators and locale case
/// mappings (`slug`, `locale*()`), and an encoding PHP's
/// `iconv()` refuses with a warning, which symfony-string refuses with an
/// exception.
const KNOWN_DIFFERENCES: &[&str] = &[
    r#"{{ "i"|u.localeUpper("tr") }}"#,
    r#"{{ "i"|u.localeLower("tr") }}"#,
    r#"{{ "i"|u.localeTitle("tr") }}"#,
    r#"{{ "é"|u.toByteString("x-unknown") }}"#,
    r#"{{ "Hello World"|slug }}"#,
    r#"{{ "Hello World"|slug("_", "en") }}"#,
];

#[test]
fn edge_case_templates_render_as_in_php() {
    let data = data();
    let failures = differences(data["templates"].as_array().unwrap(), TEMPLATES, |case| {
        text(&case["template"])
    });
    let (known, failures): (Vec<_>, Vec<_>) = failures.into_iter().partition(|f| {
        KNOWN_DIFFERENCES
            .iter()
            .any(|k| f.starts_with(&format!("{k}\n")))
    });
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
