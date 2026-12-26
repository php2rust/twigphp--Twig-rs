//! Port of Resources/functions.php: the deprecated
//! `Twig\Extra\Markdown\html_to_markdown()` function.
//!
//! Upstream: twig/markdown-extra Resources/functions.php

use php2rs_compatibility_tools::value::PhpArray;
use symfony_deprecation_contracts::trigger_deprecation;
use twig::Error;

use crate::runtime;

/// `html_to_markdown($body, $options)`: deprecated since twig/markdown-extra
/// 3.9 (upstream's notice names twig/markdown-extra since 3.31), then
/// `MarkdownExtension::htmlToMarkdown()`.
///
/// # Errors
///
/// `HtmlConverter::convert()`'s `InvalidArgumentException`s.
pub fn html_to_markdown(body: &[u8], options: &PhpArray) -> Result<Vec<u8>, Error> {
    trigger_deprecation(
        b"twig/markdown-extra",
        b"3.9.0",
        b"Using the internal \"Twig\\Extra\\Markdown\\html_to_markdown\" function is deprecated.",
    );
    runtime::html_to_markdown(body, options)
}
