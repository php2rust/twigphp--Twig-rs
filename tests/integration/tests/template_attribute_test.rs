//! TemplateTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689:
//! the `getAttribute()` methods. The PHP test classes are
//! [`twig_integration::template_classes`]; `TemplateForTest`'s source
//! context is `new Source('', 'index.twig')`. Names, data sets and
//! messages are PHPUnit's.
//!
//! Upstream: twig/twig tests/TemplateTest.php

use std::rc::Rc;
#[expect(
    clippy::disallowed_types,
    reason = "php-value's Object is Arc<dyn PhpObject>, and the template Source is shared"
)]
use std::sync::Arc;

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::object::{ArrayObject, Closure, StdClass};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use twig::extension::sandbox::SandboxExtension;
use twig::runtime::core::get_attribute;
use twig::sandbox::security_policy::SecurityPolicy;
use twig::template::{ANY_CALL, ARRAY_CALL, METHOD_CALL};
use twig::{Environment, EnvironmentOptions, Error, ErrorKind, Source};
use twig_integration::template_classes::{
    TemplateArrayAccess, TemplateArrayAccessObject, TemplateGetIsMethods,
    TemplateMagicMethodExceptionObject, TemplateMagicMethodObject, TemplateMagicPropertyObject,
    TemplateMagicPropertyObjectWithException, TemplateMethodAndPropObject, TemplateMethodObject,
    TemplatePropertyObject, TemplatePropertyObjectAndArrayAccess,
    TemplatePropertyObjectAndIterator, TemplatePropertyObjectDefinedWithUndefinedValue,
};

use crate::findings_test::{environment, sets};

fn s(text: &str) -> Value {
    Value::from(text)
}

#[expect(
    clippy::disallowed_types,
    reason = "php-value's Object is Arc<dyn PhpObject>, and the template Source is shared"
)]
fn object(object: impl PhpObject + 'static) -> Value {
    Value::Object(Arc::new(object))
}

fn array(entries: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(
            Key::from_value(&s(key)).unwrap_or(Key::Int(0)),
            value.clone(),
        );
    }
    array
}

/// `new Environment(new ArrayLoader(), ['strict_variables' => $strict])`.
fn twig(strict: bool) -> Environment {
    Environment::with_options(
        Vec::new(),
        EnvironmentOptions {
            strict_variables: strict,
            ..EnvironmentOptions::default()
        },
    )
    .expect("an environment")
}

/// `(new TemplateForTest($twig))->getSourceContext()`.
#[expect(
    clippy::disallowed_types,
    reason = "php-value's Object is Arc<dyn PhpObject>, and the template Source is shared"
)]
fn source() -> Arc<Source> {
    Arc::new(Source::new("", "index.twig"))
}

/// `CoreExtension::getAttribute($twig, $source, $object, $item,
/// $arguments, $type, $isDefinedTest)`.
fn attribute(
    twig: &Environment,
    object: &Value,
    item: &Value,
    kind: &str,
    is_defined_test: bool,
) -> Result<Value, Error> {
    get_attribute(
        twig,
        &source(),
        object,
        item,
        &PhpArray::new(),
        kind,
        is_defined_test,
        false,
        false,
        -1,
    )
}

/// A data set of `getGetAttributeTests`: defined, value, object, item,
/// type, and the exception message of the strict test.
struct AttributeTest {
    defined: bool,
    value: Value,
    object: Value,
    item: Value,
    kind: &'static str,
    exception_message: Option<&'static str>,
}

/// `getGetAttributeTests`.
#[expect(
    clippy::too_many_lines,
    reason = "the data sets of the upstream provider"
)]
fn get_attribute_tests() -> Vec<AttributeTest> {
    let plain = array(&[
        ("defined", s("defined")),
        ("zero", Value::Int(0)),
        ("null", Value::Null),
        ("1", Value::Int(1)),
        ("bar", Value::Bool(true)),
        ("foo", Value::Bool(true)),
        ("baz", s("baz")),
        ("baf", s("baf")),
        ("09", s("09")),
        ("+4", s("+4")),
    ]);
    let method_object = object(TemplateMethodObject);
    let basic_tests: [(bool, Value, Value); 13] = [
        (true, s("defined"), s("defined")),
        (false, Value::Null, s("undefined")),
        (false, Value::Null, s("protected")),
        (true, Value::Int(0), s("zero")),
        (true, Value::Int(1), Value::Int(1)),
        (true, Value::Int(1), Value::Float(1.0)),
        (true, Value::Null, s("null")),
        (true, Value::Bool(true), s("bar")),
        (true, Value::Bool(true), s("foo")),
        (true, s("baz"), s("baz")),
        (true, s("baf"), s("baf")),
        (true, s("09"), s("09")),
        (true, s("+4"), s("+4")),
    ];
    // (object, type, is a stdClass or TemplatePropertyObject, is the method object)
    let test_objects: [(Value, &str, bool, bool); 10] = [
        (Value::Array(plain.clone()), ARRAY_CALL, false, false),
        (
            object(TemplateArrayAccessObject::default()),
            ARRAY_CALL,
            false,
            false,
        ),
        (
            object(ArrayObject::new(plain.clone())),
            ANY_CALL,
            false,
            false,
        ),
        (StdClass::object(plain), ANY_CALL, true, false),
        (
            object(TemplateMagicPropertyObject::default()),
            ANY_CALL,
            false,
            false,
        ),
        (method_object.clone(), METHOD_CALL, false, true),
        (method_object.clone(), ANY_CALL, false, true),
        (object(TemplatePropertyObject), ANY_CALL, true, false),
        (
            object(TemplatePropertyObjectAndIterator),
            ANY_CALL,
            true,
            false,
        ),
        (
            object(TemplatePropertyObjectAndArrayAccess::default()),
            ANY_CALL,
            true,
            false,
        ),
    ];
    let test = |defined, value, object: &Value, item, kind| AttributeTest {
        defined,
        value,
        object: object.clone(),
        item,
        kind,
        exception_message: None,
    };

    let mut tests = Vec::new();
    for (object, kind, has_properties, is_method_object) in &test_objects {
        for (defined, value, item) in &basic_tests {
            // properties cannot be numbers
            if *has_properties && is_numeric(item) {
                continue;
            }
            if *is_method_object && *item == s("+4") {
                continue;
            }
            tests.push(test(*defined, value.clone(), object, item.clone(), *kind));
        }
    }

    // additional properties tests
    tests.push(test(
        true,
        Value::Null,
        &object(TemplatePropertyObjectDefinedWithUndefinedValue),
        s("foo"),
        ANY_CALL,
    ));

    // additional method tests
    let magic_method_object = object(TemplateMagicMethodObject);
    for (value, item) in [
        ("defined", "defined"),
        ("defined", "DEFINED"),
        ("defined", "getDefined"),
        ("defined", "GETDEFINED"),
        ("static", "static"),
        ("static", "getStatic"),
    ] {
        tests.push(test(true, s(value), &method_object, s(item), METHOD_CALL));
    }
    tests.push(test(
        true,
        s("__call_undefined"),
        &magic_method_object,
        s("undefined"),
        METHOD_CALL,
    ));
    tests.push(test(
        true,
        s("__call_UNDEFINED"),
        &magic_method_object,
        s("UNDEFINED"),
        METHOD_CALL,
    ));

    // add the same tests for the any type
    let count = tests.len();
    for i in 0..count {
        if tests[i].kind != ANY_CALL {
            let mut copy = test(
                tests[i].defined,
                tests[i].value.clone(),
                &tests[i].object,
                tests[i].item.clone(),
                ANY_CALL,
            );
            copy.exception_message = tests[i].exception_message;
            tests.push(copy);
        }
    }

    // additional method tests
    let method_and_prop_object = object(TemplateMethodAndPropObject);
    for (defined, value, item, kind) in [
        (true, Value::from("a"), "a", ANY_CALL),
        (true, Value::from("a"), "a", METHOD_CALL),
        (false, Value::Null, "a", ARRAY_CALL),
        (true, Value::from("b_prop"), "b", ANY_CALL),
        (true, Value::from("b"), "B", ANY_CALL),
        (true, Value::from("b"), "b", METHOD_CALL),
        (true, Value::from("b"), "B", METHOD_CALL),
        (false, Value::Null, "b", ARRAY_CALL),
        (false, Value::Null, "c", ANY_CALL),
        (false, Value::Null, "c", METHOD_CALL),
        (false, Value::Null, "c", ARRAY_CALL),
    ] {
        tests.push(test(defined, value, &method_and_prop_object, s(item), kind));
    }

    tests.push(test(
        true,
        Value::Array(array(&[("foo", s("bar"))])),
        &object(TemplateArrayAccess::default()),
        s("vars"),
        ANY_CALL,
    ));

    // test for Closure::__invoke()
    let closure = Closure::object(|_| Value::from("closure called"));
    tests.push(test(
        true,
        s("closure called"),
        &closure,
        s("__invoke"),
        ANY_CALL,
    ));
    tests.push(test(
        true,
        s("closure called"),
        &closure,
        s("__invoke"),
        METHOD_CALL,
    ));

    // tests when input is not an array or object
    for (object, message) in [
        (
            Value::Int(42),
            r#"Impossible to access an attribute ("a") on a int variable ("42") in "index.twig"."#,
        ),
        (
            s("string"),
            r#"Impossible to access an attribute ("a") on a string variable ("string") in "index.twig"."#,
        ),
        (
            Value::Array(PhpArray::new()),
            r#"Key "a" does not exist as the sequence/mapping is empty in "index.twig"."#,
        ),
    ] {
        let mut t = test(false, Value::Null, &object, s("a"), ANY_CALL);
        t.exception_message = Some(message);
        tests.push(t);
    }

    tests
}

/// `is_numeric($item)`.
fn is_numeric(item: &Value) -> bool {
    match item {
        Value::Int(_) | Value::Float(_) => true,
        Value::String(s) => s.to_string_lossy().trim().parse::<f64>().is_ok(),
        _ => false,
    }
}

fn describe(test: &AttributeTest) -> String {
    let class = match &test.object {
        Value::Object(o) => o.class().to_owned(),
        other => other.debug_type(),
    };
    format!("{class}[{:?}] ({})", test.item, test.kind)
}

fn assert_php_equals(expected: &Value, actual: &Value, context: &str) {
    assert!(
        loose_equals(expected, actual),
        "{context}: expected {expected:?}, got {actual:?}"
    );
}

#[test]
fn testGetAttribute() {
    let twig = twig(false);

    for test in get_attribute_tests() {
        let value = attribute(&twig, &test.object, &test.item, test.kind, false)
            .unwrap_or_else(|e| panic!("{}: {e}", describe(&test)));
        assert_php_equals(&test.value, &value, &describe(&test));
    }
}

#[test]
fn testGetAttributeStrict() {
    let twig = twig(true);

    for test in get_attribute_tests() {
        let result = attribute(&twig, &test.object, &test.item, test.kind, false);
        if test.defined {
            let value = result.unwrap_or_else(|e| panic!("{}: {e}", describe(&test)));
            assert_php_equals(&test.value, &value, &describe(&test));
        } else {
            let error = result.expect_err(&describe(&test));
            assert_eq!(error.kind(), ErrorKind::Runtime, "{}", describe(&test));
            if let Some(message) = test.exception_message {
                let actual = String::from_utf8_lossy(error.message());
                assert!(actual.contains(message), "{}: {actual}", describe(&test));
            }
        }
    }
}

#[test]
fn testGetAttributeDefined() {
    let twig = twig(false);

    for test in get_attribute_tests() {
        let defined = attribute(&twig, &test.object, &test.item, test.kind, true)
            .unwrap_or_else(|e| panic!("{}: {e}", describe(&test)));
        assert_php_equals(&Value::Bool(test.defined), &defined, &describe(&test));
    }
}

#[test]
fn testGetAttributeDefinedStrict() {
    let twig = twig(true);

    for test in get_attribute_tests() {
        let defined = attribute(&twig, &test.object, &test.item, test.kind, true)
            .unwrap_or_else(|e| panic!("{}: {e}", describe(&test)));
        assert_php_equals(&Value::Bool(test.defined), &defined, &describe(&test));
    }
}

#[test]
fn testGetAttributeCallExceptions() {
    let twig = twig(false);

    let value = attribute(
        &twig,
        &object(TemplateMagicMethodExceptionObject),
        &s("foo"),
        ANY_CALL,
        false,
    )
    .unwrap();
    assert_eq!(value, Value::Null);
}

#[test]
fn testGetIsMethods() {
    let twig = twig(false);
    let get_is_object = object(TemplateGetIsMethods);

    // first time should not create a cache for "get"
    assert_eq!(
        attribute(&twig, &get_is_object, &s("get"), ANY_CALL, false).unwrap(),
        Value::Null
    );
    // 0 should be in the method cache now, so this should fail
    assert_eq!(
        attribute(&twig, &get_is_object, &Value::Int(0), ANY_CALL, false).unwrap(),
        Value::Null
    );
}

#[test]
fn testGetAttributeOnArrayWithConfusableKey() {
    let twig = twig(false);
    let mut confusable = PhpArray::new();
    let _ = confusable.push(s("Zero"));
    let _ = confusable.push(s("One"));
    confusable.insert(Key::Int(-1), s("MinusOne"));
    confusable.insert(Key::from_bytes(b""), s("EmptyString"));
    confusable.insert(Key::from_bytes(b"1.5"), s("FloatButString"));
    confusable.insert(
        Key::from_bytes(b"01"),
        s("IntegerButStringWithLeadingZeros"),
    );
    let confusable = Value::Array(confusable);

    for (expected, item, message) in [
        (
            "Zero",
            Value::Bool(false),
            "false is treated as 0 when accessing a sequence/mapping (equals PHP behavior)",
        ),
        (
            "One",
            Value::Bool(true),
            "true is treated as 1 when accessing a sequence/mapping (equals PHP behavior)",
        ),
        (
            "One",
            Value::Float(1.5),
            "float is casted to int when accessing a sequence/mapping (equals PHP behavior)",
        ),
        (
            "One",
            s("1"),
            "\"1\" is treated as integer 1 when accessing a sequence/mapping (equals PHP behavior)",
        ),
        (
            "MinusOne",
            Value::Float(-1.5),
            "negative float is casted to int when accessing a sequence/mapping (equals PHP behavior)",
        ),
        (
            "FloatButString",
            s("1.5"),
            "\"1.5\" is treated as-is when accessing a sequence/mapping (equals PHP behavior)",
        ),
        (
            "IntegerButStringWithLeadingZeros",
            s("01"),
            "\"01\" is treated as-is when accessing a sequence/mapping (equals PHP behavior)",
        ),
        (
            "EmptyString",
            Value::Null,
            "null is treated as \"\" when accessing a sequence/mapping (equals PHP behavior)",
        ),
    ] {
        assert_eq!(
            attribute(&twig, &confusable, &item, ANY_CALL, false).unwrap(),
            s(expected),
            "{message}"
        );
    }
}

/// `getGetAttributeWithSandbox`: with no method or property allowed, the
/// `defined` property and the `getDefined()` method are refused while the
/// sandbox is enabled, and allowed while it is not.
#[test]
fn testGetAttributeWithSandbox() {
    for (object, allowed) in [
        (object(TemplatePropertyObject), false),
        (object(TemplatePropertyObject), true),
        (object(TemplateMethodObject), false),
        (object(TemplateMethodObject), true),
    ] {
        let policy = Rc::new(SecurityPolicy::default());
        let twig =
            Environment::new(vec![Rc::new(SandboxExtension::new(policy, !allowed, None))]).unwrap();

        let result = get_attribute(
            &twig,
            &source(),
            &object,
            &s("defined"),
            &PhpArray::new(),
            ANY_CALL,
            false,
            false,
            true,
            -1,
        );
        match result {
            Ok(_) => assert!(allowed, "{object:?} must be refused"),
            Err(e) => {
                assert!(!allowed, "{object:?} must be allowed: {e}");
                assert!(
                    matches!(
                        e.kind(),
                        ErrorKind::SecurityNotAllowedMethod | ErrorKind::SecurityNotAllowedProperty
                    ),
                    "{e}"
                );
                assert!(String::from_utf8_lossy(e.message()).contains("is not allowed"));
            }
        }
    }
}

/// `getAttributeExceptions`. The templates are the `template_attribute_*`
/// set (strict variables), each named after its data set: the message's
/// `%s` is that name, where upstream names each template `index`.
#[test]
fn testGetAttributeExceptions() {
    let set = sets()
        .into_iter()
        .find(|s| s["name"] == "template_attribute_exceptions")
        .expect("the template_attribute_exceptions set");
    let env = environment(&set);
    let context = array(&[
        ("string", s("foo")),
        ("null", Value::Null),
        ("empty_array", Value::Array(PhpArray::new())),
        ("array", Value::Array(array(&[("foo", s("foo"))]))),
        ("array_access", object(TemplateArrayAccessObject::default())),
        ("object", StdClass::object(PhpArray::new())),
        (
            "magic_exception",
            object(TemplateMagicPropertyObjectWithException),
        ),
    ]);

    for (name, message) in [
        (
            "string_key",
            r#"Impossible to access a key ("a") on a string variable ("foo") in "%s" at line 1."#,
        ),
        (
            "null_key",
            r#"Impossible to access a key ("a") on a null variable in "%s" at line 1."#,
        ),
        (
            "empty_array_key",
            r#"Key "a" does not exist as the sequence/mapping is empty in "%s" at line 1."#,
        ),
        (
            "array_key",
            r#"Key "a" for sequence/mapping with keys "foo" does not exist in "%s" at line 1."#,
        ),
        (
            "array_access_key",
            r#"Key "a" does not exist in ArrayAccess-able object of class "Twig\Tests\TemplateArrayAccessObject" in "%s" at line 1."#,
        ),
        (
            "string_attribute",
            r#"Impossible to access an attribute ("a") on a string variable ("foo") in "%s" at line 1."#,
        ),
        (
            "string_method",
            r#"Impossible to invoke a method ("a") on a string variable ("foo") in "%s" at line 1."#,
        ),
        (
            "null_attribute",
            r#"Impossible to access an attribute ("a") on a null variable in "%s" at line 1."#,
        ),
        (
            "null_method",
            r#"Impossible to invoke a method ("a") on a null variable in "%s" at line 1."#,
        ),
        (
            "array_method",
            r#"Impossible to invoke a method ("a") on a sequence/mapping in "%s" at line 1."#,
        ),
        (
            "empty_array_attribute",
            r#"Key "a" does not exist as the sequence/mapping is empty in "%s" at line 1."#,
        ),
        (
            "array_attribute",
            r#"Key "a" for sequence/mapping with keys "foo" does not exist in "%s" at line 1."#,
        ),
        (
            "array_negative_attribute",
            r#"Key "-10" for sequence/mapping with keys "foo" does not exist in "%s" at line 1."#,
        ),
        (
            "array_access_attribute",
            r#"Neither the property "a" nor one of the methods "a()", "geta()", "isa()", "hasa()" or "__call()" exist and have public access in class "Twig\Tests\TemplateArrayAccessObject" in "%s" at line 1."#,
        ),
        (
            "macro_missing_method",
            r#"Neither the property "missing_method" nor one of the methods "missing_method()", "getmissing_method()", "ismissing_method()", "hasmissing_method()" or "__call()" exist and have public access in class "Twig\Tests\TemplateArrayAccessObject" in "%s" at line 1."#,
        ),
        (
            "magic_exception_attribute",
            r#"An exception has been thrown during the rendering of a template ("Hey! Don't try to isset me!") in "%s" at line 1."#,
        ),
        (
            "object_key",
            r#"Impossible to access a key "a" on an object of class "stdClass" that does not implement ArrayAccess interface in "%s" at line 1."#,
        ),
    ] {
        let error = env
            .render(name.as_bytes(), context.clone())
            .expect_err("Accessing an invalid attribute should throw an exception.");
        assert_eq!(error.kind(), ErrorKind::Runtime, "{name}: {error}");
        assert_eq!(
            String::from_utf8_lossy(error.message()),
            message.replace("%s", name),
            "{name}"
        );
    }
}

/// An object that keeps a private property, as the entities of the
/// Doctrine packages do.
#[derive(Debug)]
struct PrivateProperty(Value);

impl PhpObject for PrivateProperty {
    fn class(&self) -> &'static str {
        "PrivateProperty"
    }

    /// `ReflectionProperty` reads the property here.
    fn properties(&self) -> PhpArray {
        array(&[("name", self.0.clone())])
    }

    fn try_property(&self, _: &[u8]) -> Result<Option<Value>, Thrown> {
        Ok(None)
    }

    fn methods(&self) -> Vec<String> {
        vec!["getName".to_owned()]
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        (name == "getName").then(|| Ok(s("from the method")))
    }
}

#[test]
fn a_method_answers_for_a_private_property() {
    for value in [Value::Null, s("private")] {
        assert_eq!(
            s("from the method"),
            attribute(
                &twig(true),
                &object(PrivateProperty(value)),
                &s("name"),
                ANY_CALL,
                false
            )
            .expect("the value")
        );
    }
}

/// `TemplateMagicPrivatePropertyObject`: `__isset()` and `__get()` answer
/// for its private `$title`.
#[derive(Debug)]
struct MagicPrivateProperty;

impl PhpObject for MagicPrivateProperty {
    fn class(&self) -> &'static str {
        "Twig\\Tests\\TemplateMagicPrivatePropertyObject"
    }

    fn properties(&self) -> PhpArray {
        array(&[("title", s("private"))])
    }

    fn try_property(&self, name: &[u8]) -> Result<Option<Value>, Thrown> {
        Ok((name == b"title").then(|| s("magic")))
    }
}

/// `TemplateAttributeResolution`: a constant, a private property with a
/// getter and one without.
#[derive(Debug)]
struct AttributeResolution;

impl PhpObject for AttributeResolution {
    fn class(&self) -> &'static str {
        "Twig\\Tests\\TemplateAttributeResolution"
    }

    fn properties(&self) -> PhpArray {
        array(&[("hidden", s("property")), ("secret", s("property"))])
    }

    fn try_property(&self, _: &[u8]) -> Result<Option<Value>, Thrown> {
        Ok(None)
    }

    fn methods(&self) -> Vec<String> {
        vec!["getHidden".to_owned()]
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("getHidden")
            .then(|| Ok(s("getter")))
    }
}

/// The class constant is one of the application's constants.
#[test]
fn testRepeatedObjectAttributeLookupsResolveConsistently() {
    let twig = twig(true);
    twig.core_options_mut().constants.push((
        b"Twig\\Tests\\TemplateAttributeResolution::NAME".to_vec(),
        s("constant"),
    ));
    let object = object(AttributeResolution);
    let get = |name: &str, is_defined: bool| {
        attribute(&twig, &object, &s(name), ANY_CALL, is_defined).expect("the value")
    };

    for _ in 0..2 {
        assert_eq!(s("constant"), get("NAME", false));
        assert_eq!(Value::Bool(true), get("NAME", true));
        assert_eq!(s("getter"), get("hidden", false));
        assert_eq!(Value::Bool(true), get("hidden", true));
        assert_eq!(Value::Bool(false), get("secret", true));
    }
}

#[test]
fn testGetAttributeOnPrivatePropertyStillUsesMagicIsset() {
    assert_eq!(
        s("magic"),
        attribute(
            &twig(true),
            &object(MagicPrivateProperty),
            &s("title"),
            ANY_CALL,
            false
        )
        .expect("the value")
    );
}
