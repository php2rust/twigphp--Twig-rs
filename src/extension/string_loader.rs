//! Port of Twig\Extension\StringLoaderExtension.php: the
//! `template_from_string` function.
//!
//! The strings known when the templates are compiled are compiled with
//! them ([`crate::compiler::compile_set`]); the others are read at run
//! time: see [`crate::runtime::string_loader`].
//!
//! Upstream: twig/twig src/Extension/StringLoaderExtension.php

use super::Extension;
use crate::callable::TwigCallable;
use crate::runtime::string_loader::CALLABLE;

/// `StringLoaderExtension`.
#[derive(Debug, Clone, Copy, Default)]
pub struct StringLoaderExtension;

impl Extension for StringLoaderExtension {
    fn name(&self) -> &'static str {
        "Twig\\Extension\\StringLoaderExtension"
    }

    fn functions(&self) -> Vec<TwigCallable> {
        vec![TwigCallable::function("template_from_string", Some(CALLABLE)).needs_environment()]
    }
}
