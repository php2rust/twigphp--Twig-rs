//! The run-time classes of the extra packages' services, as the container
//! makes them and gives them to the `twig` service.
//!
//! Upstream: none

use std::slice;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::Result;
use symfony_twig_bridge::service::EnvironmentObject;

use crate::support::register_run_time_classes;

fn construct(registry: &ClassRegistry, class: &str, arguments: &PhpArray) -> Result<Value> {
    registry
        .class(class)
        .unwrap()
        .constructor
        .as_ref()
        .unwrap()
        .call(arguments)
}

fn registry() -> ClassRegistry {
    let mut registry = ClassRegistry::new();
    register_run_time_classes(&mut registry);
    twig_extra_bundle::register_classes(&mut registry);
    registry
}

/// `$twig->addExtension(new $class())`, then whether `$twig` has `filter`.
#[rstest]
#[case::cssinliner("CssInliner\\CssInlinerExtension", "inline_css")]
#[case::html("Html\\HtmlExtension", "data_uri")]
#[case::inky("Inky\\InkyExtension", "inky_to_html")]
#[case::intl("Intl\\IntlExtension", "format_currency")]
#[case::markdown("Markdown\\MarkdownExtension", "markdown_to_html")]
#[case::string("String\\StringExtension", "slug")]
fn the_environment_takes_the_extension(#[case] class: &str, #[case] filter: &str) {
    let registry = registry();
    let loader = construct(
        &registry,
        "Twig\\Loader\\FilesystemLoader",
        &PhpArray::new(),
    )
    .unwrap();
    let twig = construct(&registry, "Twig\\Environment", &php_array![0 => loader]).unwrap();
    let extension = construct(
        &registry,
        &format!("Twig\\Extra\\{class}"),
        &PhpArray::new(),
    )
    .unwrap();
    twig.as_object()
        .unwrap()
        .call_method("addExtension", slice::from_ref(&extension))
        .unwrap()
        .unwrap();

    let found = EnvironmentObject::of(&twig)
        .unwrap()
        .with_environment(|environment| {
            Ok(environment.filter(filter.as_bytes()).unwrap().is_some())
        })
        .unwrap();
    assert!(found);
}

/// PHP's message, without its "called in ... on line ..." ending.
#[test]
fn the_markdown_runtime_refuses_another_object() {
    let registry = registry();
    let extension = construct(
        &registry,
        "Twig\\Extra\\Markdown\\MarkdownExtension",
        &PhpArray::new(),
    )
    .unwrap();
    let error = construct(
        &registry,
        "Twig\\Extra\\Markdown\\MarkdownRuntime",
        &php_array![0 => extension],
    )
    .unwrap_err();
    assert_eq!(
        "Twig\\Extra\\Markdown\\MarkdownRuntime::__construct(): Argument #1 ($converter) must be of type Twig\\Extra\\Markdown\\MarkdownInterface, Twig\\Extra\\Markdown\\MarkdownExtension given",
        error.message()
    );
}
