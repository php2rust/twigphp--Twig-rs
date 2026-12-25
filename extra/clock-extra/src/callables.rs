//! The attributes of `ClockExtension`'s methods, as reflection gives them
//! to `AttributeExtension`.
//!
//! The build script includes this file too, to compile the test templates
//! with the extension's callables.
//!
//! Upstream: twig/clock-extra ClockExtension.php

use twig::extension::attribute::{
    AsTwigFunction, AttributeExtension, ClassMetadata, MethodMetadata, MethodParameter,
    TwigAttribute,
};
use twig::util::callable_arguments::Parameter;

/// `ClockExtension::class`.
pub const CLASS: &str = "Twig\\Extra\\Clock\\ClockExtension";

fn method(name: &str) -> MethodMetadata {
    MethodMetadata {
        name: name.to_owned(),
        parameters: vec![MethodParameter::new(
            Parameter::required("env"),
            Some("Twig\\Environment"),
        )],
        attributes: vec![TwigAttribute::Function(AsTwigFunction {
            name: name.to_owned(),
            ..AsTwigFunction::default()
        })],
        rust: Some(format!("::twig_clock_extra::runtime::{name}")),
    }
}

/// `new AttributeExtension(ClockExtension::class)`: the functions; a
/// runtime loader makes the [`crate::ClockExtension`] when a template
/// calls one of them.
#[must_use]
pub fn attribute_extension() -> AttributeExtension {
    AttributeExtension::new(ClassMetadata {
        name: CLASS.to_owned(),
        methods: vec![method("now"), method("today")],
    })
    .of_extension()
}
