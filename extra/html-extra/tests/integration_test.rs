//! Tests/IntegrationTest.php at twig/html-extra 7147611979df81edb78baf7d003860b72e335c3f
//! (`Twig\Test\IntegrationTestCase` over Tests/Fixtures): every case,
//! compiled by build.rs, rendered with the recorded `--DATA--` and
//! compared with what PHP rendered (`data/html_extra.json`, whose recorder
//! also checks PHP's output against `--EXPECT--` and `--EXCEPTION--`).
//! The package has no `.legacy.test` fixture, so `testLegacyIntegration`
//! has no case.
//!
//! The recording's "templates" are edge cases of every filter and
//! function (argument types, errors, escaping, MIME types), rendered the
//! same way.
//!
//! Upstream: twig/html-extra Tests/IntegrationTest.php

use serde_json::Value as Json;
use twig::loader::CompiledEntry;

use crate::generated::{FIXTURES, TEMPLATES};
use crate::{array_of, data, environment, error_text, text, value, without_php_call_site};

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
            Ok(templates) => {
                let data = case
                    .get("data")
                    .map_or_else(Default::default, |d| array_of(value(d)));
                match environment(templates).render(b"index.twig", data) {
                    Ok(out) => String::from_utf8_lossy(&out)
                        .trim_matches(|c| c == '\n' || c == ' ')
                        .to_owned(),
                    Err(e) => error_text(&e),
                }
            }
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

#[test]
fn testIntegration() {
    let data = data();
    let failures = differences(data["fixtures"].as_array().unwrap(), FIXTURES, |case| {
        format!("{} #{}", case["file"].as_str().unwrap(), case["case"])
    });
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Templates whose output differs from PHP's (docs/differences.md): the
/// MIME type symfony-mime's rules give for these bytes is not the one PHP's
/// libmagic gives.
const KNOWN_DIFFERENCES: &[&str] = &[r#"{{ "\x00\x01\x02\x03\xff\xfe"|data_uri }}"#];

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
