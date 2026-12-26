//! TemplateTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689:
//! `ArrayAccess` and `\Stringable` keys. The templates are the
//! `template_keys*` sets of `tests/data/findings_templates.json` (lax or
//! strict, compiled with or without the sandbox extension); the PHP test
//! classes are [`twig_integration::template_classes`]. Names, data sets
//! and assertions are PHPUnit's.
//!
//! Upstream: twig/twig tests/TemplateTest.php

#![expect(
    clippy::disallowed_types,
    reason = "php-value's Object is Arc<dyn PhpObject>: PHP object handles are shared"
)]

use std::rc::Rc;
use std::sync::Arc;

use php2rs_compatibility_tools::value::object::{ArrayIterator, ArrayObject};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value};
use twig::extension::Extension;
use twig::extension::sandbox::SandboxExtension;
use twig::sandbox::SecurityPolicy;
use twig::{Environment, Error, ErrorKind};
use twig_integration::template_classes::{
    ArraySubclass, SplObjectStorage, TemplateStringableKey, TemplateTrackingArrayAccess,
};

use crate::findings_test::{environment_with, sets};

const KEY_CLASS: &str = "Twig\\Tests\\TemplateStringableKey";
const TRACKING_CLASS: &str = "Twig\\Tests\\TemplateTrackingArrayAccess";

/// `getStrictVariablesModes`.
const STRICT_MODES: [bool; 2] = [false, true];

/// The environment of the `template_keys*` set for `strict`, with a
/// sandbox extension enabled for `policy`, if any.
fn twig(strict: bool, policy: Option<SecurityPolicy>) -> Environment {
    let name = match (strict, policy.is_some()) {
        (false, false) => "template_keys",
        (true, false) => "template_keys_strict",
        (false, true) => "template_keys_sandbox",
        (true, true) => "template_keys_strict_sandbox",
    };
    let set = sets()
        .into_iter()
        .find(|s| s["name"] == name)
        .unwrap_or_else(|| panic!("no set {name}"));
    let extensions: Vec<Rc<dyn Extension>> = policy
        .map(|p| Rc::new(SandboxExtension::new(Rc::new(p), true, None)) as Rc<dyn Extension>)
        .into_iter()
        .collect();
    environment_with(&set, extensions)
}

/// `new SecurityPolicy([], [], $methods, $properties, [])`.
fn policy(methods: &[(&str, &[&str])], properties: &[(&str, &[&str])]) -> SecurityPolicy {
    SecurityPolicy::new(&[], &[], methods, properties, &[], &[])
}

fn storage() -> PhpArray {
    let mut array = PhpArray::new();
    array.insert(Key::from_bytes(b"string"), Value::from("value"));
    array
}

fn object<T: PhpObject>(object: &Arc<T>) -> Value {
    Value::Object(Arc::clone(object) as Arc<dyn PhpObject>)
}

fn context(entries: &[(&str, Value)]) -> PhpArray {
    let mut context = PhpArray::new();
    for (key, value) in entries {
        context.insert(*key, value.clone());
    }
    context
}

fn render(twig: &Environment, template: &str, context: PhpArray) -> Result<String, Error> {
    twig.render(template.as_bytes(), context)
        .map(|o| String::from_utf8_lossy(&o).into_owned())
}

/// Whether `calls` is exactly `[$key]` (`assertSame([$key], ...)`).
fn only_key(data: &TemplateTrackingArrayAccess, calls: &[Value]) -> bool {
    calls.len() == 1 && data.is_key(&calls[0])
}

const fn is_security_error(error: &Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::Security
            | ErrorKind::SecurityNotAllowedTag
            | ErrorKind::SecurityNotAllowedFilter
            | ErrorKind::SecurityNotAllowedFunction
            | ErrorKind::SecurityNotAllowedTest
            | ErrorKind::SecurityNotAllowedMethod
            | ErrorKind::SecurityNotAllowedProperty
    )
}

#[test]
fn testArrayWithStringableKeyIsConsistentAcrossStrictModes() {
    for strict in STRICT_MODES {
        let twig = twig(strict, None);
        let key = Arc::new(TemplateStringableKey::default());

        assert_eq!(
            render(
                &twig,
                "array_object",
                context(&[("array", Value::Array(storage())), ("object", object(&key))])
            )
            .unwrap(),
            "value",
            "strict: {strict}"
        );
    }
}

/// The containers of `getStringableKeyArrayAccessContainers`.
fn internal_containers() -> Vec<(&'static str, Value)> {
    vec![
        (
            "ArrayObject",
            Value::Object(Arc::new(ArrayObject::new(storage()))),
        ),
        (
            "ArrayIterator",
            Value::Object(Arc::new(ArrayIterator::new(storage()))),
        ),
        (
            "RecursiveArrayIterator",
            Value::Object(Arc::new(ArraySubclass::recursive_array_iterator(storage()))),
        ),
    ]
}

/// `getStringableKeyArrayAccessContainers`.
#[test]
fn testStringableKeyIsCoercedForInternalArrayAccess() {
    for strict in STRICT_MODES {
        for sandboxed in [false, true] {
            for (container, data) in internal_containers() {
                let case = format!("strict: {strict}, sandboxed: {sandboxed}, {container}");
                let twig = twig(
                    strict,
                    sandboxed.then(|| policy(&[(KEY_CLASS, &["__toString"])], &[])),
                );
                let key = Arc::new(TemplateStringableKey::default());

                assert_eq!(
                    render(
                        &twig,
                        "data_key",
                        context(&[("data", data), ("key", object(&key))])
                    )
                    .unwrap_or_else(|e| panic!("{case}: {e}")),
                    "value",
                    "{case}"
                );
                assert_eq!(key.to_string_calls(), 1, "{case}");
            }
        }
    }
}

/// `getStringableKeySubclassArrayAccessContainers`: subclasses are not
/// part of `CoreExtension::ARRAY_LIKE_CLASSES`, so the sandbox checks the
/// key as a property.
#[test]
fn testStringableKeyIsCoercedForSubclassesOfInternalArrayAccess() {
    for strict in STRICT_MODES {
        for sandboxed in [false, true] {
            for data in [
                ArraySubclass::array_object_subclass(storage()),
                ArraySubclass::array_iterator_subclass(storage()),
            ] {
                let class = data.class().to_owned();
                let case = format!("strict: {strict}, sandboxed: {sandboxed}, {class}");
                let twig = twig(
                    strict,
                    sandboxed.then(|| {
                        policy(
                            &[(KEY_CLASS, &["__toString"])],
                            &[(class.as_str(), &["string"])],
                        )
                    }),
                );
                let key = Arc::new(TemplateStringableKey::default());
                let data = Value::Object(Arc::new(data));

                assert_eq!(
                    render(
                        &twig,
                        "data_key",
                        context(&[("data", data), ("key", object(&key))])
                    )
                    .unwrap_or_else(|e| panic!("{case}: {e}")),
                    "value",
                    "{case}"
                );
                assert_eq!(key.to_string_calls(), 1, "{case}");
            }
        }
    }
}

#[test]
fn testArrayAccessWithObjectKeyKeepsTheObjectKey() {
    for strict in STRICT_MODES {
        let twig = twig(strict, None);
        let key = Arc::new(TemplateStringableKey::default());
        let mut data = SplObjectStorage::default();
        data.set(object(&key), Value::from("value"));

        assert_eq!(
            render(
                &twig,
                "data_key",
                context(&[
                    ("data", Value::Object(Arc::new(data))),
                    ("key", object(&key))
                ])
            )
            .unwrap(),
            "value",
            "strict: {strict}"
        );
        assert_eq!(key.to_string_calls(), 0, "strict: {strict}");
    }
}

#[test]
fn testArrayAccessLookupDoesNotRepeatOffsetChecks() {
    for strict in STRICT_MODES {
        let twig = twig(strict, None);
        let key = Arc::new(TemplateStringableKey::default());
        let data = Arc::new(TemplateTrackingArrayAccess::new(object(&key), false));

        assert_eq!(
            render(
                &twig,
                "data_key",
                context(&[("data", object(&data)), ("key", object(&key))])
            )
            .unwrap(),
            "value",
            "strict: {strict}"
        );
        assert!(
            only_key(&data, &data.offset_exists_calls()),
            "strict: {strict}"
        );
        assert!(
            only_key(&data, &data.offset_get_calls()),
            "strict: {strict}"
        );
        assert_eq!(key.to_string_calls(), 0, "strict: {strict}");
    }
}

#[test]
fn testArrayAccessDefinedTestDoesNotReadTheOffset() {
    let twig = twig(false, None);
    let key = Arc::new(TemplateStringableKey::default());
    let data = Arc::new(TemplateTrackingArrayAccess::new(object(&key), false));

    assert_eq!(
        render(
            &twig,
            "defined",
            context(&[("data", object(&data)), ("key", object(&key))])
        )
        .unwrap(),
        "yes"
    );
    assert!(only_key(&data, &data.offset_exists_calls()));
    assert_eq!(data.offset_get_calls(), Vec::<Value>::new());
}

#[test]
fn testRejectedStringableArrayAccessKeyRethrowsOriginalTypeError() {
    for strict in STRICT_MODES {
        let twig = twig(strict, None);
        let key = Arc::new(TemplateStringableKey::default());
        let data = Arc::new(TemplateTrackingArrayAccess::new(object(&key), true));

        let error = render(
            &twig,
            "data_key",
            context(&[("data", object(&data)), ("key", object(&key))]),
        )
        .expect_err("The original TypeError must be rethrown.");
        assert_eq!(
            error.kind(),
            ErrorKind::Runtime,
            "strict: {strict}: {error}"
        );
        let thrown = data.offset_exists_error().expect("offsetExists() threw");
        let previous = error.previous().expect("a previous error");
        assert_eq!(previous.class(), thrown.class, "strict: {strict}");
        assert_eq!(
            previous.message(),
            thrown.message.as_bytes(),
            "strict: {strict}"
        );

        assert!(
            only_key(&data, &data.offset_exists_calls()),
            "strict: {strict}"
        );
        assert!(data.offset_get_calls().is_empty(), "strict: {strict}");
        assert_eq!(key.to_string_calls(), 0, "strict: {strict}");
    }
}

#[test]
fn testSandboxDoesNotAuthorizeStringPropertyForArrayAccessObjectKey() {
    for strict in STRICT_MODES {
        let twig = twig(
            strict,
            Some(policy(
                &[(KEY_CLASS, &["__toString"])],
                &[(TRACKING_CLASS, &["string"])],
            )),
        );
        let key = Arc::new(TemplateStringableKey::default());
        let data = Arc::new(TemplateTrackingArrayAccess::new(object(&key), false));

        let error = render(
            &twig,
            "data_key",
            context(&[("data", object(&data)), ("key", object(&key))]),
        )
        .expect_err("a SecurityNotAllowedPropertyError");
        assert_eq!(
            error.kind(),
            ErrorKind::SecurityNotAllowedProperty,
            "strict: {strict}: {error}"
        );
        assert!(data.offset_exists_calls().is_empty(), "strict: {strict}");
        assert!(data.offset_get_calls().is_empty(), "strict: {strict}");
    }
}

#[test]
fn testArrayWithStringableKeyIsCheckedBySandbox() {
    for strict in STRICT_MODES {
        let key = Arc::new(TemplateStringableKey::default());
        let context = context(&[("array", Value::Array(storage())), ("key", object(&key))]);

        let twig = twig(strict, Some(policy(&[], &[])));
        let error = render(&twig, "array_key", context.clone())
            .expect_err("The sandbox must reject the __toString() coercion of the array key.");
        assert!(is_security_error(&error), "strict: {strict}: {error}");
        assert!(
            String::from_utf8_lossy(error.message())
                .to_lowercase()
                .contains("__tostring"),
            "strict: {strict}: {error}"
        );
        assert_eq!(key.to_string_calls(), 0, "strict: {strict}");

        let twig = twig_with_key_allowed(strict);
        assert_eq!(
            render(&twig, "array_key", context).unwrap(),
            "value",
            "strict: {strict}"
        );
        assert_eq!(key.to_string_calls(), 1, "strict: {strict}");
    }
}

fn twig_with_key_allowed(strict: bool) -> Environment {
    twig(strict, Some(policy(&[(KEY_CLASS, &["__toString"])], &[])))
}

#[test]
fn testInternalArrayAccessWithStringableKeyIsCheckedBySandbox() {
    for strict in STRICT_MODES {
        let key = Arc::new(TemplateStringableKey::default());
        let twig = twig(strict, Some(policy(&[], &[])));

        let error = render(
            &twig,
            "data_key",
            context(&[
                ("data", Value::Object(Arc::new(ArrayObject::new(storage())))),
                ("key", object(&key)),
            ]),
        )
        .expect_err("The sandbox must reject the __toString() coercion of the ArrayAccess key.");
        assert!(is_security_error(&error), "strict: {strict}: {error}");
        assert!(
            String::from_utf8_lossy(error.message())
                .to_lowercase()
                .contains("__tostring"),
            "strict: {strict}: {error}"
        );
        assert_eq!(key.to_string_calls(), 0, "strict: {strict}");
    }
}

#[test]
fn testSandboxedArrayAccessWithObjectKeyKeepsTheObjectKey() {
    let key = Arc::new(TemplateStringableKey::default());
    let mut data = SplObjectStorage::default();
    data.set(object(&key), Value::from("value"));

    let twig = twig_with_key_allowed(false);

    assert_eq!(
        render(
            &twig,
            "data_key",
            context(&[
                ("data", Value::Object(Arc::new(data))),
                ("key", object(&key))
            ])
        )
        .unwrap(),
        "value"
    );
    assert_eq!(key.to_string_calls(), 0);
}
