//! Tests/IntegrationTest.php of twig/cache-extra at twig/twig
//! 8e37d923b298a6a82023b741ec49db46bf443689 (`Twig\Test\IntegrationTestCase`
//! over Tests/Fixtures, a `CacheRuntime` over a new `ArrayAdapter` for
//! each environment): every case, compiled by build.rs, rendered and
//! compared with what PHP rendered (`data/cache_extra.json`, whose
//! recorder also checks PHP's output against `--EXPECT--`). The package
//! has no `.legacy.test` fixture, so `testLegacyIntegration` has no case.
//!
//! The recording's "templates" are edge cases of the tag (keys of each
//! type, invalid keys, `ttl` and `tags` values, modifiers, the body's
//! scope and errors, escaping), rendered the same way.
//!
//! Upstream: twig/cache-extra extra/cache-extra/Tests/IntegrationTest.php

use php2rs_compatibility_tools::value::Value;
use serde_json::Value as Json;
use twig::loader::CompiledEntry;

use crate::generated::{FIXTURES, TEMPLATES};
use crate::{context, data, environment, error_text, text, without_php_call_site};

/// What runs the templates: their compiled code, or the interpreter that
/// reads them at run time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Engine {
    Compiled,
    Interpreter,
}

/// What each case renders against what PHP rendered: the differences.
fn differences(
    cases: &[Json],
    compiled: &[Result<&'static [CompiledEntry], &'static [u8]>],
    trim: bool,
    id: impl Fn(&Json) -> String,
) -> Vec<String> {
    [Engine::Compiled, Engine::Interpreter]
        .into_iter()
        .flat_map(|engine| differences_of(cases, compiled, trim, engine, &id))
        .collect()
}

/// [`differences`] with one engine.
fn differences_of(
    cases: &[Json],
    compiled: &[Result<&'static [CompiledEntry], &'static [u8]>],
    trim: bool,
    engine: Engine,
    id: impl Fn(&Json) -> String,
) -> Vec<String> {
    assert_eq!(cases.len(), compiled.len());
    let trimmed = |s: String| {
        if trim {
            s.trim_matches(|c| c == '\n' || c == ' ').to_owned()
        } else {
            s
        }
    };
    let mut failures = Vec::new();
    for (case, compiled) in cases.iter().zip(compiled) {
        let expected = case.get("output").map_or_else(
            || without_php_call_site(&text(&case["error"])),
            |o| trimmed(text(o)),
        );
        let got = match compiled {
            Err(e) => String::from_utf8_lossy(e).into_owned(),
            Ok(templates) => {
                let env = environment(templates, true, None);
                env.interpret_templates(engine == Engine::Interpreter);
                env.add_global("global", Value::from("global")).unwrap();
                match env.render(b"index.twig", context(&case["data"])) {
                    Ok(out) => trimmed(String::from_utf8_lossy(&out).into_owned()),
                    Err(e) => error_text(&e),
                }
            }
        };
        if got != expected {
            failures.push(format!(
                "{} ({engine:?})\n  expected: {expected:?}\n  got:      {got:?}",
                id(case)
            ));
        }
    }
    failures
}

#[test]
fn testIntegration() {
    let data = data();
    let failures = differences(
        data["fixtures"].as_array().unwrap(),
        FIXTURES,
        true,
        |case| format!("{} #{}", case["file"].as_str().unwrap(), case["case"]),
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn edge_case_templates_render_as_in_php() {
    let data = data();
    let failures = differences(
        data["templates"].as_array().unwrap(),
        TEMPLATES,
        false,
        |case| text(&case["templates"][0][1]),
    );
    assert!(
        failures.is_empty(),
        "{} differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
