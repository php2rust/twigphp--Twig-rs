//! Extension/AttributeExtensionTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689.
//! Names and assertions are PHPUnit's. The fixture classes
//! (`Fixtures/ExtensionWithAttributes.php`, `FilterWithoutValue.php`,
//! `TestWithoutValue.php`) are given as the metadata the converter writes
//! for them: each public method, its parameters with their named type,
//! and its attributes. `assertEquals()` of two callables compares their
//! debug representation (every option).
//!
//! Upstream: twig/twig tests/Extension/AttributeExtensionTest.php

use std::rc::Rc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use twig::callable::DeprecatedCallableInfo;
use twig::extension::attribute::{
    AsTwigFilter, AsTwigFunction, AsTwigTest, AttributeExtension, ClassMetadata, MethodMetadata,
    MethodParameter, TwigAttribute,
};
use twig::extension::{Extension, ExtensionSet};
use twig::interpreter::functions::{NamedFunction, missing};
use twig::runtime::{Call, R};
use twig::util::callable_arguments::Parameter;
use twig::{ErrorKind, TwigCallable};

const EXTENSION_WITH_ATTRIBUTES: &str = r"Twig\Tests\Extension\Fixtures\ExtensionWithAttributes";

/// A parameter `$name` of type `type_name` (`None`: untyped or a union).
fn param(name: &str, type_name: Option<&str>) -> MethodParameter {
    MethodParameter::new(Parameter::required(name), type_name)
}

/// A variadic parameter `...$name`.
fn variadic(name: &str, type_name: Option<&str>) -> MethodParameter {
    MethodParameter::new(Parameter::variadic(name), type_name)
}

fn method(
    name: &str,
    parameters: Vec<MethodParameter>,
    attribute: TwigAttribute,
) -> MethodMetadata {
    MethodMetadata {
        name: name.to_owned(),
        parameters,
        attributes: vec![attribute],
        rust: None,
    }
}

fn filter(name: &str) -> AsTwigFilter {
    AsTwigFilter {
        name: name.to_owned(),
        ..AsTwigFilter::default()
    }
}

fn function(name: &str) -> AsTwigFunction {
    AsTwigFunction {
        name: name.to_owned(),
        ..AsTwigFunction::default()
    }
}

fn test(name: &str) -> AsTwigTest {
    AsTwigTest {
        name: name.to_owned(),
        ..AsTwigTest::default()
    }
}

fn foo_bar() -> DeprecatedCallableInfo {
    DeprecatedCallableInfo::new("foo/bar", "1.2")
}

/// `Fixtures/ExtensionWithAttributes.php`.
#[allow(clippy::too_many_lines)]
fn extension_with_attributes() -> ClassMetadata {
    use TwigAttribute::{Filter as F, Function as Fn, Test as T};

    const ENV: Option<&str> = Some(r"Twig\Environment");
    const ARRAY: Option<&str> = Some("array");
    const BOOL: Option<&str> = Some("bool");
    const STRING: Option<&str> = Some("string");
    let s = || param("string", STRING);
    let string_or_int = |name: &str| param(name, None);

    let methods = vec![
        method(
            "fooFilter",
            vec![string_or_int("string")],
            F(AsTwigFilter {
                is_safe: Some(vec!["html".to_owned()]),
                ..filter("foo")
            }),
        ),
        method(
            "withContextFilter",
            vec![param("context", ARRAY), s()],
            F(AsTwigFilter {
                needs_context: Some(true),
                ..filter("with_context_filter")
            }),
        ),
        method(
            "withEnvFilter",
            vec![param("env", ENV), s()],
            F(filter("with_env_filter")),
        ),
        method(
            "withEnvAndContextFilter",
            vec![
                param("env", ENV),
                param("context", ARRAY),
                param("data", ARRAY),
            ],
            F(AsTwigFilter {
                needs_context: Some(true),
                ..filter("with_env_and_context_filter")
            }),
        ),
        method(
            "withSandboxFilter",
            vec![param("isSandboxed", BOOL), s()],
            F(AsTwigFilter {
                needs_is_sandboxed: Some(true),
                ..filter("with_sandbox_filter")
            }),
        ),
        method(
            "alwaysAllowedFilter",
            vec![s()],
            F(AsTwigFilter {
                always_allowed_in_sandbox: Some(true),
                ..filter("always_allowed_filter")
            }),
        ),
        method(
            "variadicFilter",
            vec![variadic("strings", STRING)],
            F(filter("variadic_filter")),
        ),
        method(
            "deprecatedFilter",
            vec![s()],
            F(AsTwigFilter {
                deprecation_info: Some(foo_bar()),
                ..filter("deprecated_filter")
            }),
        ),
        method(
            "deprecatedPositionalFilter",
            vec![s()],
            F(AsTwigFilter {
                deprecation_info: Some(foo_bar()),
                ..filter("deprecated_positional_filter")
            }),
        ),
        method("patternFilter", vec![s()], F(filter("pattern_*_filter"))),
        method(
            "fooFunction",
            vec![string_or_int("string")],
            Fn(AsTwigFunction {
                is_safe: Some(vec!["html".to_owned()]),
                ..function("foo")
            }),
        ),
        method(
            "withContextFunction",
            vec![param("context", ARRAY), s()],
            Fn(AsTwigFunction {
                needs_context: Some(true),
                ..function("with_context_function")
            }),
        ),
        method(
            "withEnvFunction",
            vec![param("env", ENV), s()],
            Fn(function("with_env_function")),
        ),
        method(
            "withEnvAndContextFunction",
            vec![param("env", ENV), param("context", ARRAY), s()],
            Fn(AsTwigFunction {
                needs_context: Some(true),
                ..function("with_env_and_context_function")
            }),
        ),
        method(
            "withSandboxFunction",
            vec![param("isSandboxed", BOOL), s()],
            Fn(AsTwigFunction {
                needs_is_sandboxed: Some(true),
                ..function("with_sandbox_function")
            }),
        ),
        method(
            "alwaysAllowedFunction",
            vec![s()],
            Fn(AsTwigFunction {
                always_allowed_in_sandbox: Some(true),
                ..function("always_allowed_function")
            }),
        ),
        method("noArgFunction", Vec::new(), Fn(function("no_arg_function"))),
        method(
            "variadicFunction",
            vec![variadic("strings", STRING)],
            Fn(function("variadic_function")),
        ),
        method(
            "deprecatedFunction",
            vec![s()],
            Fn(AsTwigFunction {
                deprecation_info: Some(foo_bar()),
                ..function("deprecated_function")
            }),
        ),
        method(
            "deprecatedPositionalFunction",
            vec![s()],
            Fn(AsTwigFunction {
                deprecation_info: Some(foo_bar()),
                ..function("deprecated_positional_function")
            }),
        ),
        method("fooTest", vec![string_or_int("value")], T(test("foo"))),
        method(
            "variadicTest",
            vec![variadic("value", STRING)],
            T(test("variadic_test")),
        ),
        method(
            "withContextTest",
            vec![param("context", ARRAY), param("argument", None)],
            T(AsTwigTest {
                needs_context: Some(true),
                ..test("with_context_test")
            }),
        ),
        method(
            "withEnvTest",
            vec![param("env", ENV), param("argument", None)],
            T(test("with_env_test")),
        ),
        method(
            "withEnvAndContextTest",
            vec![
                param("env", ENV),
                param("context", ARRAY),
                param("argument", None),
            ],
            T(AsTwigTest {
                needs_context: Some(true),
                ..test("with_env_and_context_test")
            }),
        ),
        method(
            "withSandboxTest",
            vec![param("isSandboxed", BOOL), param("argument", None)],
            T(AsTwigTest {
                needs_is_sandboxed: Some(true),
                ..test("with_sandbox_test")
            }),
        ),
        method(
            "alwaysAllowedTest",
            vec![param("value", None)],
            T(AsTwigTest {
                always_allowed_in_sandbox: Some(true),
                ..test("always_allowed_test")
            }),
        ),
        method(
            "deprecatedTest",
            vec![param("value", None), param("argument", None)],
            T(AsTwigTest {
                deprecation_info: Some(foo_bar()),
                ..test("deprecated_test")
            }),
        ),
        method(
            "deprecatedPositionalTest",
            vec![param("value", None), param("argument", None)],
            T(AsTwigTest {
                deprecation_info: Some(foo_bar()),
                ..test("deprecated_positional_test")
            }),
        ),
    ];
    ClassMetadata {
        name: EXTENSION_WITH_ATTRIBUTES.to_owned(),
        methods,
    }
}

/// The options of a provider row: `needs_environment`, `needs_context`,
/// `needs_is_sandboxed`, `always_allowed_in_sandbox`, `is_variadic`,
/// `deprecation_info`, `is_safe`.
#[derive(Default, Clone, Copy)]
#[allow(clippy::struct_excessive_bools)]
struct Options {
    env: bool,
    context: bool,
    sandboxed: bool,
    always_allowed: bool,
    variadic: bool,
    deprecated: bool,
    safe_html: bool,
}

/// `new Twig{Filter,Function,Test}($name, [ExtensionWithAttributes::class, $method], $options)`.
fn expected(mut callable: TwigCallable, o: Options) -> TwigCallable {
    if o.context {
        callable = callable.needs_context();
    }
    if o.env {
        callable = callable.needs_environment();
    }
    if o.sandboxed {
        callable = callable.needs_is_sandboxed();
    }
    if o.variadic {
        callable = callable.variadic();
    }
    if o.always_allowed {
        callable = callable.always_allowed_in_sandbox();
    }
    if o.deprecated {
        callable = callable.deprecated(DeprecatedCallableInfo::new("foo/bar", "1.2"));
    }
    if o.safe_html {
        callable = callable.safe(&["html"]);
    }
    callable
}

fn php(method: &str) -> String {
    format!("{EXTENSION_WITH_ATTRIBUTES}::{method}")
}

const ENV: Options = Options {
    env: true,
    context: false,
    sandboxed: false,
    always_allowed: false,
    variadic: false,
    deprecated: false,
    safe_html: false,
};
const NONE: Options = Options { env: false, ..ENV };

/// `provideFilters()`.
const PROVIDE_FILTERS: &[(&str, &str, &str, Options)] = &[
    (
        "with name",
        "foo",
        "fooFilter",
        Options {
            safe_html: true,
            ..NONE
        },
    ),
    ("with env", "with_env_filter", "withEnvFilter", ENV),
    (
        "with context",
        "with_context_filter",
        "withContextFilter",
        Options {
            context: true,
            ..NONE
        },
    ),
    (
        "with env and context",
        "with_env_and_context_filter",
        "withEnvAndContextFilter",
        Options {
            context: true,
            ..ENV
        },
    ),
    (
        "with sandbox",
        "with_sandbox_filter",
        "withSandboxFilter",
        Options {
            sandboxed: true,
            ..NONE
        },
    ),
    (
        "always allowed",
        "always_allowed_filter",
        "alwaysAllowedFilter",
        Options {
            always_allowed: true,
            ..NONE
        },
    ),
    (
        "variadic",
        "variadic_filter",
        "variadicFilter",
        Options {
            variadic: true,
            ..NONE
        },
    ),
    (
        "deprecated",
        "deprecated_filter",
        "deprecatedFilter",
        Options {
            deprecated: true,
            ..NONE
        },
    ),
    (
        "deprecated positional",
        "deprecated_positional_filter",
        "deprecatedPositionalFilter",
        Options {
            deprecated: true,
            ..NONE
        },
    ),
    ("pattern", "pattern_*_filter", "patternFilter", NONE),
];

/// `provideFunctions()`.
const PROVIDE_FUNCTIONS: &[(&str, &str, &str, Options)] = &[
    (
        "with name",
        "foo",
        "fooFunction",
        Options {
            safe_html: true,
            ..NONE
        },
    ),
    ("with env", "with_env_function", "withEnvFunction", ENV),
    (
        "with context",
        "with_context_function",
        "withContextFunction",
        Options {
            context: true,
            ..NONE
        },
    ),
    (
        "with env and context",
        "with_env_and_context_function",
        "withEnvAndContextFunction",
        Options {
            context: true,
            ..ENV
        },
    ),
    (
        "with sandbox",
        "with_sandbox_function",
        "withSandboxFunction",
        Options {
            sandboxed: true,
            ..NONE
        },
    ),
    (
        "always allowed",
        "always_allowed_function",
        "alwaysAllowedFunction",
        Options {
            always_allowed: true,
            ..NONE
        },
    ),
    ("no argument", "no_arg_function", "noArgFunction", NONE),
    (
        "variadic",
        "variadic_function",
        "variadicFunction",
        Options {
            variadic: true,
            ..NONE
        },
    ),
    (
        "deprecated",
        "deprecated_function",
        "deprecatedFunction",
        Options {
            deprecated: true,
            ..NONE
        },
    ),
    (
        "deprecated positional",
        "deprecated_positional_function",
        "deprecatedPositionalFunction",
        Options {
            deprecated: true,
            ..NONE
        },
    ),
];

/// `provideTests()`.
const PROVIDE_TESTS: &[(&str, &str, &str, Options)] = &[
    ("with name", "foo", "fooTest", NONE),
    ("with env", "with_env_test", "withEnvTest", ENV),
    (
        "with context",
        "with_context_test",
        "withContextTest",
        Options {
            context: true,
            ..NONE
        },
    ),
    (
        "with env and context",
        "with_env_and_context_test",
        "withEnvAndContextTest",
        Options {
            context: true,
            ..ENV
        },
    ),
    (
        "with sandbox",
        "with_sandbox_test",
        "withSandboxTest",
        Options {
            sandboxed: true,
            ..NONE
        },
    ),
    (
        "always allowed",
        "always_allowed_test",
        "alwaysAllowedTest",
        Options {
            always_allowed: true,
            ..NONE
        },
    ),
    (
        "variadic",
        "variadic_test",
        "variadicTest",
        Options {
            variadic: true,
            ..NONE
        },
    ),
    (
        "deprecated",
        "deprecated_test",
        "deprecatedTest",
        Options {
            deprecated: true,
            ..NONE
        },
    ),
    (
        "deprecated positional",
        "deprecated_positional_test",
        "deprecatedPositionalTest",
        Options {
            deprecated: true,
            ..NONE
        },
    ),
];

/// The callable named `name` of `callables`, equal to `expected`.
fn assert_registered(kind: &str, callables: &[TwigCallable], expected: &TwigCallable, row: &str) {
    let found = callables
        .iter()
        .find(|c| c.name() == expected.name())
        .unwrap_or_else(|| {
            panic!(
                "{kind} \"{}\" is not registered. ({row})",
                String::from_utf8_lossy(expected.name())
            )
        });
    assert_eq!(format!("{expected:?}"), format!("{found:?}"), "{row}");
}

#[test]
fn testFilter() {
    for (row, name, method, options) in PROVIDE_FILTERS {
        let extension = AttributeExtension::new(extension_with_attributes());
        let filters = extension.get_filters().unwrap();
        let callable = expected(TwigCallable::filter(name, Some(&php(method))), *options);
        assert_registered("Filter", &filters, &callable, row);
    }
}

#[test]
fn testFunction() {
    for (row, name, method, options) in PROVIDE_FUNCTIONS {
        let extension = AttributeExtension::new(extension_with_attributes());
        let functions = extension.get_functions().unwrap();
        let callable = expected(TwigCallable::function(name, Some(&php(method))), *options);
        assert_registered("Function", &functions, &callable, row);
    }
}

#[test]
fn testTest() {
    for (row, name, method, options) in PROVIDE_TESTS {
        let extension = AttributeExtension::new(extension_with_attributes());
        let tests = extension.get_tests().unwrap();
        let callable = expected(TwigCallable::test(name, Some(&php(method))), *options);
        assert_registered("Test", &tests, &callable, row);
    }
}

#[test]
fn testFilterRequireOneArgument() {
    let class = r"Twig\Tests\Extension\Fixtures\FilterWithoutValue";
    let extension = AttributeExtension::new(ClassMetadata {
        name: class.to_owned(),
        methods: vec![method(
            "myFilter",
            Vec::new(),
            TwigAttribute::Filter(filter("my_filter")),
        )],
    });

    let e = extension.get_tests().unwrap_err();
    assert_eq!(ErrorKind::Logic, e.kind());
    assert_eq!(
        format!("\"{class}::myFilter()\" needs at least 1 arguments to be used AsTwigFilter, but only 0 defined.").as_bytes(),
        e.message()
    );
}

#[test]
fn testTestRequireOneArgument() {
    let class = r"Twig\Tests\Extension\Fixtures\TestWithoutValue";
    let extension = AttributeExtension::new(ClassMetadata {
        name: class.to_owned(),
        methods: vec![method(
            "myTest",
            Vec::new(),
            TwigAttribute::Test(test("my_test")),
        )],
    });

    let e = extension.get_tests().unwrap_err();
    assert_eq!(ErrorKind::Logic, e.kind());
    assert_eq!(
        format!("\"{class}::myTest()\" needs at least 1 arguments to be used AsTwigTest, but only 0 defined.").as_bytes(),
        e.message()
    );
}

#[test]
fn testMultipleRegistrations() {
    let extension1: Rc<dyn Extension> =
        Rc::new(AttributeExtension::new(extension_with_attributes()));
    let extension2: Rc<dyn Extension> = Rc::new(AttributeExtension::new(ClassMetadata {
        name: "stdClass".to_owned(),
        methods: Vec::new(),
    }));
    let extension_set = ExtensionSet::new(vec![Rc::clone(&extension1), Rc::clone(&extension2)]);

    assert_eq!(2, extension_set.extensions().len());
    assert!(extension_set.filter(b"foo").is_some());

    assert!(Rc::ptr_eq(
        &extension1,
        &extension_set
            .get_extension(EXTENSION_WITH_ATTRIBUTES)
            .unwrap()
    ));
    assert!(Rc::ptr_eq(
        &extension2,
        &extension_set.get_extension("stdClass").unwrap()
    ));

    let e = extension_set
        .get_extension(AttributeExtension::CLASS)
        .err()
        .unwrap();
    assert_eq!(ErrorKind::Runtime, e.kind());
    assert_eq!(
        br#"The "Twig\Extension\AttributeExtension" extension is not enabled."#,
        e.message()
    );
}

/// Not upstream: the environment gives the `LogicException` when it is
/// made, as PHP gives it at the first lookup of a callable.
#[test]
fn environment_gives_the_logic_exception() {
    let extension = AttributeExtension::new(ClassMetadata {
        name: "App\\Broken".to_owned(),
        methods: vec![method(
            "myFilter",
            Vec::new(),
            TwigAttribute::Filter(filter("my_filter")),
        )],
    });
    let e = twig::Environment::new(vec![Rc::new(extension)])
        .err()
        .unwrap();
    assert_eq!(ErrorKind::Logic, e.kind());
}

/// An extension with one filter, whose method has this Rust path.
fn loud_extension(rust: Option<&str>) -> AttributeExtension {
    AttributeExtension::new(ClassMetadata {
        name: "App\\Loud".to_owned(),
        methods: vec![MethodMetadata {
            rust: rust.map(str::to_owned),
            ..method(
                "loud",
                vec![MethodParameter::new(Parameter::required("text"), None)],
                TwigAttribute::Filter(filter("loud")),
            )
        }],
    })
}

#[expect(
    clippy::needless_pass_by_value,
    clippy::unnecessary_wraps,
    reason = "the signature of a callable"
)]
fn loud(_: &Call<'_>, arguments: Vec<Value>) -> R {
    let text = arguments[0].to_php_string().unwrap();
    Ok(Value::from(format!("{}!", text.to_string_lossy()).as_str()))
}

const LOUD: NamedFunction = ("::attribute_extension_test::loud", loud);

fn rendered(extension: AttributeExtension) -> String {
    let twig = twig::Environment::new(vec![Rc::new(extension)]).unwrap();
    let template = twig.create_template(b"{{ 'a'|loud }}", None).unwrap();
    String::from_utf8_lossy(&template.render(&twig, PhpArray::new()).unwrap()).into_owned()
}

/// Not upstream: the code of a method that has no Rust function of its own.
#[test]
fn a_method_is_called_by_its_binding() {
    let extension = loud_extension(None)
        .with_binding(|callable, parameters| callable.by_name(parameters, loud));
    assert_eq!("a!", rendered(extension));
}

/// Not upstream: the Rust function of a method, in a template that is read
/// at run time.
#[test]
fn a_method_is_called_by_its_named_function() {
    let extension = loud_extension(Some(LOUD.0)).with_named_functions(&[LOUD]);
    assert_eq!(missing(&extension), Vec::<String>::new());
    assert_eq!("a!", rendered(extension));
}
