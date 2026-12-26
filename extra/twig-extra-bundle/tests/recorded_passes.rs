//! Replays `data/extra_bundle_passes.json` (`oracle/recorders/twig_extra_bundle_passes.php`,
//! `scripts/record.sh twig-extra-bundle-passes`): `MissingExtensionSuggestorPass`
//! and `TwigCachePoolPass` run on containers of several shapes, and the
//! definitions (class, parent, method calls) and aliases left, or the
//! exception.
//!
//! The class registry declares the symfony/cache classes the scenarios
//! name, tag-aware as PHP's `is_a()` answered.
//!
//! Upstream: none
#![expect(
    clippy::disallowed_types,
    reason = "symfony-rs's ContainerBuilder takes its class registry as Arc"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use serde_json::{Value as Json, json};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::parameter_bag::ParameterBag;
use symfony_dependency_injection::{ClassMetadata, ClassRegistry, Definition, Reference};
use twig_extra_bundle::dependency_injection::compiler::{
    MissingExtensionSuggestorPass, TAG_AWARE_ADAPTER_INTERFACE, TwigCachePoolPass,
};

fn data() -> Json {
    serde_json::from_str(include_str!("data/extra_bundle_passes.json")).unwrap()
}

/// A recorded value as a PHP value.
fn php(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => Value::Int(n.as_i64().unwrap()),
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

fn string(value: &Value) -> String {
    value
        .to_php_string()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

/// A PHP value as the recorder writes it.
fn recorded(value: &Value) -> Json {
    if let Some(reference) = Reference::from_value(value) {
        return json!({ "ref": reference.id() });
    }
    match value {
        Value::Null => Json::Null,
        Value::Bool(b) => json!(b),
        Value::Int(i) => json!(i),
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

/// The symfony/cache classes, tag-aware as recorded.
fn classes(data: &Json) -> ClassRegistry {
    let mut classes = ClassRegistry::new();
    classes.add_class(ClassMetadata::interface(TAG_AWARE_ADAPTER_INTERFACE));
    for entry in data["classes"].as_array().unwrap() {
        let class = ClassMetadata::class(entry[0].as_str().unwrap());
        classes.add_class(if entry[1].as_bool().unwrap() {
            class.with_interfaces(&[TAG_AWARE_ADAPTER_INTERFACE])
        } else {
            class
        });
    }
    classes
}

#[test]
fn classes_are_tag_aware_as_in_php() {
    let data = data();
    let classes = classes(&data);
    for entry in data["classes"].as_array().unwrap() {
        assert_eq!(
            entry[1].as_bool().unwrap(),
            classes.is_a(entry[0].as_str().unwrap(), TAG_AWARE_ADAPTER_INTERFACE),
            "{}",
            entry[0]
        );
    }
}

#[test]
fn passes_process_as_in_php() {
    let data = data();
    let classes = Arc::new(classes(&data));
    for scenario in data["scenarios"].as_array().unwrap() {
        let name = &scenario["name"];
        let mut container = ContainerBuilder::with_parameter_bag(
            ParameterBag::new(&array(&scenario["parameters"])).unwrap(),
        );
        container.set_class_registry(classes.clone());
        for (id, shape) in array(&scenario["definitions_in"]).iter() {
            let Value::Array(shape) = shape else {
                panic!("not a definition shape")
            };
            let definition = match shape.get(&Key::from("parent")) {
                Some(parent) => Definition::child(&string(parent)),
                None => Definition::default(),
            };
            if let Some(class) = shape.get(&Key::from("class")) {
                definition.set_class(Some(&string(class)));
            }
            container
                .set_definition(&string(&Value::from(id.clone())), definition)
                .unwrap();
        }
        for (id, target) in array(&scenario["aliases_in"]).iter() {
            container
                .set_alias(&string(&Value::from(id.clone())), string(target))
                .unwrap();
        }

        let result = match scenario["pass"].as_str().unwrap() {
            "MissingExtensionSuggestorPass" => {
                MissingExtensionSuggestorPass.process(&mut container)
            }
            "TwigCachePoolPass" => TwigCachePoolPass.process(&mut container),
            other => panic!("unknown pass {other}"),
        };
        if let Err(e) = result {
            assert_eq!(
                scenario["error"],
                json!(format!("{}: {}", e.class(), e.message())),
                "{name}"
            );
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
                    "calls": recorded(&Value::Array(definition.method_calls())),
                })
            })
            .collect();
        assert_eq!(scenario["definitions"], json!(definitions), "{name}");

        let mut aliases: Vec<_> = container.get_aliases().iter().collect();
        aliases.sort_by_key(|(id, _)| id.to_string());
        let aliases: Vec<Json> = aliases
            .into_iter()
            .map(|(id, alias)| {
                json!({ "id": id, "target": alias.id(), "public": alias.is_public() })
            })
            .collect();
        assert_eq!(scenario["aliases"], json!(aliases), "{name}");
    }
}
