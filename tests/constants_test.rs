//! The PHP constants that the `constant` function and test know by
//! themselves, against the values recorded from PHP in
//! `data/constants.json` (`scripts/record.sh twig-constants`).
//!
//! Upstream: none

use serde_json::{Map, Value as Json};
use twig::Environment;
use twig::runtime::Value;
use twig::runtime::core::constant_value;

fn recorded() -> Map<String, Json> {
    serde_json::from_str(include_str!("data/constants.json")).expect("constants.json")
}

#[test]
fn constants_match_php() {
    let env = Environment::default();
    let mut failures = Vec::new();
    for (name, json) in recorded() {
        let want = match &json {
            // PHP_EOL is the platform's; the recording is Linux's.
            Json::String(_) if name == "PHP_EOL" && cfg!(windows) => Value::from("\r\n"),
            Json::String(s) => Value::from(s.as_str()),
            Json::Number(n) => n
                .as_i64()
                .map_or_else(|| Value::Float(n.as_f64().unwrap()), Value::Int),
            other => panic!("{name}: {other}"),
        };
        let constant = Value::from(name.as_str());
        match constant_value(&env, &constant, &Value::Null, false) {
            Ok(got) if got == want => {}
            got => failures.push(format!("{name}: got {got:?}, want {want:?}")),
        }
        let defined = constant_value(&env, &constant, &Value::Null, true).unwrap();
        if defined != Value::Bool(true) {
            failures.push(format!("{name} is not defined"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
