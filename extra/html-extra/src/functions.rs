//! Port of Resources/functions.php: the deprecated `twig_html_classes()`
//! function.
//!
//! Upstream: twig/html-extra Resources/functions.php

use php2rs_compatibility_tools::value::Value;
use symfony_deprecation_contracts::trigger_deprecation;
use twig::Error;

use crate::runtime;

/// `twig_html_classes(...$args)`: deprecated since twig/html-extra 3.9,
/// then `HtmlExtension::htmlClasses()`.
///
/// # Errors
///
/// [`runtime::html_classes()`]'s.
pub fn twig_html_classes(args: &[Value]) -> Result<Vec<u8>, Error> {
    trigger_deprecation(
        b"twig/html-extra",
        b"3.9.0",
        b"Using the internal \"twig_html_classes\" function is deprecated.",
    );
    runtime::html_classes(args)
}
