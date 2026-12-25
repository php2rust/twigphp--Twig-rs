//! Tests/IntegrationTest.php of twig/cssinliner-extra at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689 (`Twig\Test\IntegrationTestCase`
//! over Tests/Fixtures): every case, compiled by build.rs, rendered and
//! compared with what PHP rendered (`data/cssinliner_extra.json`, whose recorder
//! also checks PHP's output against `--EXPECT--`). The package has no
//! `.legacy.test` fixture, so `testLegacyIntegration` has no case.
//!
//! The recording's "templates" are edge cases of the filter (argument
//! types, errors, escaping and its `pre_escape`), rendered the same way.
//!
//! Upstream: twig/cssinliner-extra extra/cssinliner-extra/Tests/IntegrationTest.php

use serde_json::Value as Json;
use twig::loader::CompiledEntry;

use crate::generated::{FIXTURES, TEMPLATES};
use crate::{context, data, environment, error_text, text, without_php_call_site};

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
                match environment(templates).render(b"index.twig", context(&case["data"])) {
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

#[test]
fn edge_case_templates_render_as_in_php() {
    let data = data();
    let failures = differences(data["templates"].as_array().unwrap(), TEMPLATES, |case| {
        text(&case["template"])
    });
    assert!(
        failures.is_empty(),
        "{} differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
