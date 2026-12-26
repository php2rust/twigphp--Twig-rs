//! Replays `data/extra_bundle.json` (`oracle/recorders/twig_extra_bundle.php`,
//! `scripts/record.sh twig-extra-bundle`): what PHP's `Extensions` answered,
//! and what `compileSource()` threw with the `MissingExtensionSuggestor`
//! callbacks registered on an environment that has no extra extension.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::base64;
use serde_json::{Value as Json, json};
use twig::{Environment, Source};
use twig_extra_bundle::{Extensions, MissingExtensionSuggestor};

fn data() -> Json {
    serde_json::from_str(include_str!("data/extra_bundle.json")).unwrap()
}

fn text(json: &Json) -> String {
    String::from_utf8_lossy(&base64::decode(json.as_str().unwrap().as_bytes())).into_owned()
}

/// `Extensions::getFilter()` and the other lookups.
type Get = fn(&[u8]) -> Option<(&'static str, &'static str)>;

/// PHP's `[$class_name, $package]` or `[]`.
fn found(result: Option<(&str, &str)>) -> Json {
    result.map_or_else(|| json!([]), |(class, package)| json!([class, package]))
}

#[test]
fn catalog_answers_as_in_php() {
    let data = data();
    let catalog = &data["catalog"];
    let classes: serde_json::Map<String, Json> = Extensions::get_classes()
        .into_iter()
        .map(|(name, class)| (name.to_owned(), json!(class)))
        .collect();
    assert_eq!(catalog["getClasses"], Json::Object(classes));
    let methods: [(&str, Get); 3] = [
        ("getFilter", Extensions::get_filter),
        ("getFunction", Extensions::get_function),
        ("getTag", Extensions::get_tag),
    ];
    for (method, get) in methods {
        let cases = catalog[method].as_array().unwrap();
        assert!(cases.len() > 40, "{method}");
        for case in cases {
            let name = case[0].as_str().unwrap();
            assert_eq!(case[1], found(get(name.as_bytes())), "{method}({name:?})");
        }
    }
}

/// An environment as `Resources/config/suggestor.php` and
/// `MissingExtensionSuggestorPass` make it.
fn environment() -> Environment {
    let twig = Environment::new(Vec::new()).unwrap();
    let suggestor = MissingExtensionSuggestor;

    twig.register_undefined_filter_callback(move |name| {
        suggestor.suggest_filter(name).map(|_| None)
    });

    twig.register_undefined_function_callback(move |name| {
        suggestor.suggest_function(name).map(|_| None)
    });
    twig.register_undefined_token_parser_callback(move |name| {
        suggestor.suggest_tag(name).map(|_| None)
    });
    twig
}

#[test]
fn suggestions_are_thrown_as_in_php() {
    let data = data();
    let templates = data["templates"].as_array().unwrap();
    assert_eq!(25, templates.len());
    let mut failures = Vec::new();
    for case in templates {
        let template = text(&case["template"]);
        let expected = case.get("error").map_or_else(|| "ok".to_owned(), text);
        let got = match environment().compile_source(Source::new(template.clone(), "index.twig")) {
            Ok(_) => "ok".to_owned(),
            Err(e) => format!("{}: {}", e.class(), String::from_utf8_lossy(e.message())),
        };
        if got != expected {
            failures.push(format!(
                "{template:?}\n  expected: {expected}\n  got:      {got}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
