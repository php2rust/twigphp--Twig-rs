//! Port of `MarkdownExtension`: the `markdown_to_html` filter (on
//! `MarkdownRuntime`, HTML-safe) and `html_to_markdown`.
//!
//! Upstream: twig/markdown-extra MarkdownExtension.php

use twig::extension::Extension;
use twig::interpreter::functions::NamedFunction;
use twig::{TwigCallable, named_functions};

use crate::callables;

/// `MarkdownExtension`.
#[derive(Debug, Clone, Copy, Default)]
pub struct MarkdownExtension;

impl Extension for MarkdownExtension {
    fn name(&self) -> &'static str {
        "Twig\\Extra\\Markdown\\MarkdownExtension"
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        named_functions!(
            "::twig_markdown_extra::runtime",
            crate::runtime,
            [html_to_markdown_filter, markdown_to_html]
        )
    }

    fn filters(&self) -> Vec<TwigCallable> {
        callables::filters()
    }
}
