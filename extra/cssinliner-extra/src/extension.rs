//! Port of `CssInlinerExtension`.
//!
//! The `inline_css` filter; the callable is in `callables.rs`, the
//! function it calls in `runtime.rs`.
//!
//! Upstream: twig/cssinliner-extra extra/cssinliner-extra/CssInlinerExtension.php

use std::any::Any;

use twig::extension::Extension;
use twig::interpreter::functions::NamedFunction;
use twig::{TwigCallable, named_functions};

use crate::{callables, runtime};

/// The extension's class.
pub const EXTENSION: &str = "Twig\\Extra\\CssInliner\\CssInlinerExtension";

/// `CssInlinerExtension`.
#[derive(Debug, Default)]
pub struct CssInlinerExtension;

impl CssInlinerExtension {
    /// `new CssInlinerExtension()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// `CssInlinerExtension::inlineCss($body, ...$css)`:
    /// `CssToInlineStyles::convert()` of the body with the style sheets
    /// joined by newlines.
    ///
    /// # Errors
    ///
    /// What `convert()` throws (`DOMDocument::loadHTML()`'s `ValueError`
    /// for an empty body, a `RuntimeException` for a body without an
    /// element).
    pub fn inline_css(body: &[u8], css: &[&[u8]]) -> Result<Vec<u8>, twig::Error> {
        runtime::inline_css(body, css)
    }
}

impl Extension for CssInlinerExtension {
    fn name(&self) -> &'static str {
        EXTENSION
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        named_functions!(
            "::twig_cssinliner_extra::runtime",
            crate::runtime,
            [inline_css_filter]
        )
    }

    fn filters(&self) -> Vec<TwigCallable> {
        callables::filters()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}
