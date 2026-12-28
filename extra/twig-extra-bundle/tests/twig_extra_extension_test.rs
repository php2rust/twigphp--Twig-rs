//! `TwigExtraExtensionTest`. The container's class registry stands for
//! the classes upstream's test run has installed: every extra package's
//! extension and league/commonmark.
//!
//! Upstream: twig/extra-bundle Tests/DependencyInjection/TwigExtraExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "symfony-rs's ContainerBuilder takes its class registry and extensions as Arc"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::parameter_bag::ParameterBag;
use symfony_dependency_injection::{ClassMetadata, ClassRegistry, Reference};
use twig_extra_bundle::dependency_injection::{COMMON_MARK_CONVERTER, TwigExtraExtension};
use twig_extra_bundle::{Extensions, LeagueCommonMarkConverterFactory};

fn array(entries: &[(&str, Value)]) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(*key, value.clone());
    }
    Value::Array(array)
}

fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|v| Value::from(*v))))
}

#[test]
fn testDefaultConfiguration() {
    let mut parameters = PhpArray::new();
    parameters.insert("kernel.debug", Value::Bool(false));
    let mut container =
        ContainerBuilder::with_parameter_bag(ParameterBag::new(&parameters).unwrap());
    let mut classes = ClassRegistry::new();
    for (_, class) in Extensions::get_classes() {
        classes.add_class(ClassMetadata::class(class));
    }
    classes.add_class(ClassMetadata::class(COMMON_MARK_CONVERTER));
    container.set_class_registry(Arc::new(classes));

    container.register_extension(Arc::new(TwigExtraExtension::new()));
    let Value::Array(config) = array(&[(
        "commonmark",
        array(&[
            ("extra_key", Value::Bool(true)),
            (
                "renderer",
                array(&[
                    ("block_separator", Value::from("\n")),
                    ("inner_separator", Value::from("\n")),
                    ("soft_break", Value::from("\n")),
                ]),
            ),
            (
                "commonmark",
                array(&[
                    ("enable_em", Value::Bool(true)),
                    ("enable_strong", Value::Bool(true)),
                    ("use_asterisk", Value::Bool(true)),
                    ("use_underscore", Value::Bool(true)),
                    ("unordered_list_markers", list(&["-", "*", "+"])),
                ]),
            ),
            ("html_input", Value::from("escape")),
            ("allow_unsafe_links", Value::Bool(false)),
            ("max_nesting_level", Value::Int(i64::MAX)),
            ("slug_normalizer", array(&[("max_length", Value::Int(255))])),
        ]),
    )]) else {
        unreachable!()
    };
    container
        .load_from_extension("twig_extra", Some(config))
        .unwrap();
    container
        .get_compiler_pass_config()
        .set_optimization_passes(Vec::new());
    container
        .get_compiler_pass_config()
        .set_removing_passes(Vec::new());
    container
        .get_compiler_pass_config()
        .set_after_removing_passes(Vec::new());
    container.compile(false).unwrap();

    for (name, class) in Extensions::get_classes() {
        assert_eq!(
            Some(class.to_string()),
            container
                .get_definition(&format!("twig.extension.{name}"))
                .unwrap()
                .class()
        );
    }

    assert_eq!(
        Some("Twig\\Extra\\Markdown\\LeagueMarkdown".to_string()),
        container
            .get_definition("twig.markdown.default")
            .unwrap()
            .class()
    );

    let commonmark_converter_factory = container
        .get_definition("twig.markdown.league_common_mark_converter")
        .unwrap()
        .factory();
    let Value::Array(factory) = commonmark_converter_factory else {
        panic!("not an array factory: {commonmark_converter_factory:?}")
    };
    assert_eq!(
        "twig.markdown.league_common_mark_converter_factory",
        // (string) $commonmarkConverterFactory[0]: the Reference's id
        Reference::from_value(factory.get(&Key::Int(0)).unwrap())
            .unwrap()
            .id()
    );
    assert_eq!(
        "__invoke",
        factory
            .get(&Key::Int(1))
            .unwrap()
            .to_php_string()
            .unwrap()
            .to_string_lossy()
    );
}

#[test]
fn testPartialCommonMarkConfigurationKeepsLeagueDefaults() {
    let mut parameters = PhpArray::new();
    parameters.insert("kernel.debug", Value::Bool(false));
    let mut container =
        ContainerBuilder::with_parameter_bag(ParameterBag::new(&parameters).unwrap());
    let mut classes = ClassRegistry::new();
    for (_, class) in Extensions::get_classes() {
        classes.add_class(ClassMetadata::class(class));
    }
    classes.add_class(ClassMetadata::class(COMMON_MARK_CONVERTER));
    container.set_class_registry(Arc::new(classes));
    let Value::Array(config) = array(&[(
        "commonmark",
        array(&[("commonmark", array(&[("enable_em", Value::Bool(false))]))]),
    )]) else {
        unreachable!()
    };
    TwigExtraExtension::new()
        .load(&[Value::Array(config)], &mut container)
        .unwrap();

    let config = container
        .get_definition("twig.markdown.league_common_mark_converter_factory")
        .unwrap()
        .argument("$config")
        .unwrap();
    let Value::Array(config) = config else {
        panic!("not an array: {config:?}")
    };
    let Some(Value::Array(commonmark)) = config.get(&Key::from("commonmark")) else {
        panic!("no commonmark options")
    };
    assert_eq!(
        Some(&list(&["-", "*", "+"])),
        commonmark.get(&Key::from("unordered_list_markers"))
    );

    let converter = LeagueCommonMarkConverterFactory::new([], config)
        .invoke()
        .unwrap();
    assert_eq!(
        b"<p>*a*</p>\n<ul>\n<li>b</li>\n</ul>\n".to_vec(),
        converter.convert(b"*a*\n\n- b").unwrap()
    );
}
