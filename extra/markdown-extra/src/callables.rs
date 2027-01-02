//! The filters of `MarkdownExtension`. The build script includes this file
//! too, to compile the test templates with them.
//!
//! Upstream: twig/markdown-extra MarkdownExtension.php

use twig::TwigCallable;
use twig::util::callable_arguments::Parameter;

/// `getFilters()`.
pub fn filters() -> Vec<TwigCallable> {
    vec![
        TwigCallable::filter(
            "markdown_to_html",
            Some("[Twig\\Extra\\Markdown\\MarkdownRuntime, convert]"),
        )
        .rust(
            "::twig_markdown_extra::runtime::markdown_to_html",
            vec![Parameter::required("body")],
        )
        .safe(&["html"]),
        TwigCallable::filter(
            "html_to_markdown",
            Some("[Twig\\Extra\\Markdown\\MarkdownExtension, htmlToMarkdown]"),
        )
        .rust(
            "::twig_markdown_extra::runtime::html_to_markdown_filter",
            vec![
                Parameter::required("body"),
                Parameter::array_default("options"),
            ],
        ),
    ]
}
