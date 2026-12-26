//! ExpressionParserTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689:
//! the four tests that render. The other tests parse or compile only and
//! are in the twig crate. Names and assertions are PHPUnit's;
//! data-provider rows are written out as findings sets, which PHP renders
//! too (`tests/data/findings.json`):
//!
//! - `binding_power_*`: `getBindingPowerTests()`, with the row name in
//!   `row`. The expected result of each row is the PHP expression's value
//!   the recorder computes as upstream's provider does (`binding_power`).
//! - `null_safe_*` and `null_safe_invalid_*`: the null-safe providers, with
//!   the expected output or message in `expected`. A context value
//!   `{"(object)": {...}}` is a `stdClass`.
//! - `object_destructuring_once`: `next_value()` is the test's function,
//!   in the findings extension; it counts with `calls()`'s counter.
//!
//! Upstream: twig/twig tests/ExpressionParserTest.php

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{PhpString, Value};
use serde_json::Value as Json;
use twig::error::ErrorKind;
use twig_integration::findings::{calls_count, reset_calls};

use crate::findings_test::{context, environment, json_value, recorded, sets};

/// The sets whose name starts with `prefix`, in order.
fn sets_named(prefix: &str) -> Vec<Json> {
    let sets: Vec<Json> = sets()
        .into_iter()
        .filter(|s| s["name"].as_str().is_some_and(|n| n.starts_with(prefix)))
        .collect();
    assert!(!sets.is_empty(), "no {prefix} set");
    sets
}

/// `$env->render($name, $context)` with the set's context.
fn render(set: &Json, name: &str) -> Result<String, twig::Error> {
    let env = environment(set);
    env.load(name.as_bytes())
        .and_then(|t| t.render(&env, context(set)))
        .map(|out| String::from_utf8(out).unwrap())
}

#[test]
fn testBindingPower() {
    let results = &recorded()["binding_power"];
    for set in sets_named("binding_power_") {
        let row = set["row"].as_str().unwrap();
        let expected_result = json_value(
            results
                .get(row)
                .unwrap_or_else(|| panic!("no recorded result for {row}")),
        );

        let rendered = render(&set, "expression").unwrap();
        assert_eq!(render(&set, "expected").unwrap(), rendered, "{row}");
        assert!(
            loose_equals(
                &expected_result,
                &Value::String(PhpString::from(rendered.as_str()))
            ),
            "{row}: {expected_result:?} == {rendered:?}"
        );
    }
}

#[test]
fn testNullSafeOperator() {
    for set in sets_named("null_safe_") {
        if set["name"]
            .as_str()
            .unwrap()
            .starts_with("null_safe_invalid_")
        {
            continue;
        }
        let expected = set["expected"].as_str().unwrap();

        assert_eq!(
            expected,
            render(&set, "template").unwrap(),
            "{}",
            set["name"]
        );
    }
}

#[test]
fn testInvalidNullSafeOperatorShortCircuiting() {
    for set in sets_named("null_safe_invalid_") {
        let expected = set["expected"].as_str().unwrap();

        let error = render(&set, "template").unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Runtime, "{}", set["name"]);
        let message = String::from_utf8_lossy(error.message()).into_owned();
        assert!(message.contains(expected), "{message}");
    }
}

#[test]
fn testObjectDestructuringEvaluatesRightHandExpressionOnce() {
    let set = sets_named("object_destructuring_once").remove(0);
    reset_calls();

    assert_eq!("1 1 1 1", render(&set, "template").unwrap());
    assert_eq!(1, calls_count());
}
