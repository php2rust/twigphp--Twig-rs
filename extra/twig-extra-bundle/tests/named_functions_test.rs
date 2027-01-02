//! Each filter, function and test of the extra extensions works in a
//! template that is read at run time: its Rust function is in the list of
//! its extension.
//!
//! Upstream: none

use rstest::rstest;
use twig::extension::Extension;
use twig::interpreter::functions::missing;
use twig_cssinliner_extra::CssInlinerExtension;
use twig_html_extra::HtmlExtension;
use twig_inky_extra::InkyExtension;
use twig_intl_extra::IntlExtension;
use twig_markdown_extra::MarkdownExtension;
use twig_string_extra::StringExtension;

#[rstest]
#[case::css(&CssInlinerExtension)]
#[case::html(&HtmlExtension::new(None))]
#[case::inky(&InkyExtension)]
#[case::intl(&IntlExtension::default())]
#[case::markdown(&MarkdownExtension)]
#[case::string(&StringExtension::default())]
fn the_list_has_each_function_of_the_extension(#[case] extension: &dyn Extension) {
    assert_eq!(missing(extension), Vec::<String>::new());
}
