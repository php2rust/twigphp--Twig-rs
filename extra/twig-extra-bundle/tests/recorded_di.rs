//! Replays `data/extra_bundle_di.json` (`oracle/recorders/twig_extra_bundle_di.php`,
//! `scripts/record.sh twig-extra-bundle-di`): for each scenario (the extra
//! packages installed, whether league/commonmark is, the parameters and
//! the configs), the config PHP's `Processor` made with `Configuration`, and
//! the definitions and aliases `TwigExtraExtension` loaded into a
//! compiled `ContainerBuilder`, or the exception.
//!
//! The installed packages are the container's class registry here: their
//! extension classes, and `CommonMarkConverter`.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "symfony-rs's ContainerBuilder takes its class registry and extensions as Arc"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use serde_json::{Value as Json, json};
use symfony_config::definition::Processor;
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::parameter_bag::ParameterBag;
use symfony_dependency_injection::{ClassMetadata, ClassRegistry, Reference};
use twig_extra_bundle::Extensions;
use twig_extra_bundle::dependency_injection::{
    COMMON_MARK_CONVERTER, Configuration, TwigExtraExtension,
};

fn data() -> Json {
    serde_json::from_str(include_str!("data/extra_bundle_di.json")).unwrap()
}

/// A recorded value as a PHP value: `{"array": [[key, value], ...]}` is an
/// array, the rest are scalars.
fn php(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => n
            .as_i64()
            .map_or_else(|| Value::Float(n.as_f64().unwrap()), Value::Int),
        Json::String(s) => Value::from(s.as_str()),
        Json::Object(o) => {
            let mut array = PhpArray::new();
            for pair in o["array"].as_array().unwrap() {
                let key = match &pair[0] {
                    Json::Number(n) => Key::Int(n.as_i64().unwrap()),
                    Json::String(s) => Key::from(s.as_str()),
                    other => panic!("not a key: {other}"),
                };
                array.insert(key, php(&pair[1]));
            }
            Value::Array(array)
        }
        Json::Array(_) => panic!("not a recorded value: {json}"),
    }
}

fn array(json: &Json) -> PhpArray {
    match php(json) {
        Value::Array(a) => a,
        other => panic!("not an array: {other:?}"),
    }
}

/// A PHP value as the recorder writes it.
fn recorded(value: &Value) -> Json {
    if let Some(reference) = Reference::from_value(value) {
        return json!({ "ref": reference.id() });
    }
    if let Some(iterator) = IteratorArgument::from_value(value) {
        return json!({ "tagged_iterator": iterator.tag() });
    }
    match value {
        Value::Null => Json::Null,
        Value::Bool(b) => json!(b),
        Value::Int(i) => json!(i),
        Value::Float(f) => json!(f),
        Value::String(s) => json!(s.to_string_lossy()),
        Value::Array(a) => {
            let pairs: Vec<Json> = a
                .iter()
                .map(|(k, v)| {
                    let key = match k {
                        Key::Int(i) => json!(i),
                        Key::Str(s) => json!(s.to_string_lossy()),
                    };
                    json!([key, recorded(v)])
                })
                .collect();
            json!({ "array": pairs })
        }
        other => panic!("unexpected value: {other:?}"),
    }
}

fn error(class: &str, message: &str) -> Json {
    json!(format!("{class}: {message}"))
}

/// The scenario's container: its parameters and installed classes.
fn container(scenario: &Json) -> ContainerBuilder {
    let mut container = ContainerBuilder::with_parameter_bag(
        ParameterBag::new(&array(&scenario["parameters"])).unwrap(),
    );
    let mut classes = ClassRegistry::new();
    let installed: Vec<&str> = scenario["installed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|name| name.as_str().unwrap())
        .collect();
    for (name, class) in Extensions::get_classes() {
        if installed.contains(&name) {
            classes.add_class(ClassMetadata::class(class));
        }
    }
    if scenario["commonmark"].as_bool().unwrap() {
        classes.add_class(ClassMetadata::class(COMMON_MARK_CONVERTER));
    }
    container.set_class_registry(Arc::new(classes));
    container
}

fn configs(scenario: &Json) -> Vec<PhpArray> {
    array(&scenario["configs"])
        .iter()
        .map(|(_, config)| match config {
            Value::Array(a) => a.clone(),
            other => panic!("not a config: {other:?}"),
        })
        .collect()
}

#[test]
fn configuration_processes_as_in_php() {
    for scenario in data().as_array().unwrap() {
        let name = &scenario["name"];
        let container = container(scenario);
        let configs = PhpArray::list(configs(scenario).into_iter().map(Value::Array));
        let processed = Processor::new()
            .process_configuration(&Configuration::new(container.class_registry()), &configs);
        match processed {
            Ok(config) => assert_eq!(
                scenario["config"],
                recorded(&Value::Array(config)),
                "{name}"
            ),
            Err(e) => assert_eq!(
                scenario["config_error"],
                error(e.class().name(), &String::from_utf8_lossy(e.get_message())),
                "{name}"
            ),
        }
    }
}

#[test]
fn extension_loads_as_in_php() {
    for scenario in data().as_array().unwrap() {
        let name = &scenario["name"];
        let mut container = container(scenario);
        container.register_extension(Arc::new(TwigExtraExtension::new()));
        let result = (|| {
            for config in configs(scenario) {
                container.load_from_extension("twig_extra", Some(config))?;
            }
            container
                .get_compiler_pass_config()
                .set_optimization_passes(Vec::new());
            container
                .get_compiler_pass_config()
                .set_removing_passes(Vec::new());
            container
                .get_compiler_pass_config()
                .set_after_removing_passes(Vec::new());
            container.compile(false)
        })();
        if let Err(e) = result {
            assert_eq!(scenario["error"], error(&e.class(), &e.message()), "{name}");
            continue;
        }
        assert!(
            scenario.get("error").is_none(),
            "{name}: PHP threw {}",
            scenario["error"]
        );

        let mut definitions: Vec<_> = container.get_definitions().iter().collect();
        definitions.sort_by_key(|(id, _)| id.to_string());
        let definitions: Vec<Json> = definitions
            .into_iter()
            .map(|(id, definition)| {
                json!({
                    "id": id,
                    "class": definition.class(),
                    "parent": definition.parent(),
                    "public": definition.is_public(),
                    "tags": recorded(&Value::Array(definition.tags())),
                    "arguments": recorded(&Value::Array(definition.arguments())),
                    "factory": recorded(&definition.factory()),
                })
            })
            .collect();
        assert_eq!(
            scenario
                .get("definitions")
                .cloned()
                .unwrap_or_else(|| json!([])),
            json!(definitions),
            "{name}"
        );

        let mut aliases: Vec<_> = container.get_aliases().iter().collect();
        aliases.sort_by_key(|(id, _)| id.to_string());
        let aliases: Vec<Json> = aliases
            .into_iter()
            .map(|(id, alias)| json!({ "id": id, "target": alias.id(), "public": alias.is_public() }))
            .collect();
        assert_eq!(
            scenario
                .get("aliases")
                .cloned()
                .unwrap_or_else(|| json!([])),
            json!(aliases),
            "{name}"
        );
    }
}
