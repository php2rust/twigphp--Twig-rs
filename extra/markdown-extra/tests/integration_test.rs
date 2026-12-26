//! Tests/IntegrationTest.php at twig/markdown-extra 8a8e3c28ed17b03ed4965b2e265a018d61f00ba5
//! (`Twig\Test\IntegrationTestCase` over Tests/Fixtures): every case,
//! compiled by build.rs, rendered with the recorded `--DATA--` and
//! compared with what PHP rendered (`data/markdown_extra.json`, whose
//! recorder also checks PHP's output against `--EXPECT--`).
//!
//! Upstream: twig/markdown-extra Tests/IntegrationTest.php

use php2rs_compatibility_tools::value::Value;
use twig::EnvironmentOptions;
use twig_markdown_extra::{DefaultMarkdown, MarkdownInterface};

use crate::generated::FIXTURES;
use crate::{array, bytes, data, environment, error_text};

#[test]
fn testIntegration() {
    let data = data();
    let cases = data["fixtures"].as_array().unwrap();
    assert_eq!(cases.len(), FIXTURES.len());
    let mut failures = Vec::new();
    for (case, compiled) in cases.iter().zip(FIXTURES) {
        let id = format!("{} #{}", case["file"].as_str().unwrap(), case["case"]);
        let expected = case.get("output").map_or_else(
            || String::from_utf8_lossy(&bytes(&case["error"])).into_owned(),
            |o| String::from_utf8_lossy(&bytes(o)).into_owned(),
        );
        let got = match compiled {
            Err(e) => String::from_utf8_lossy(e).into_owned(),
            Ok(templates) => {
                let options = EnvironmentOptions {
                    strict_variables: true,
                    ..EnvironmentOptions::default()
                };
                let twig = environment(templates, options, || {
                    Box::new(DefaultMarkdown::new()) as Box<dyn MarkdownInterface>
                });
                twig.add_global("global", Value::from("global")).unwrap();
                match twig.render(b"index.twig", array(&case["data"])) {
                    Ok(out) => String::from_utf8_lossy(&out)
                        .trim_matches(|c| c == '\n' || c == ' ')
                        .to_owned(),
                    Err(e) => error_text(&e),
                }
            }
        };
        if got != expected {
            failures.push(format!(
                "{id}\n  expected: {expected:?}\n  got:      {got:?}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
