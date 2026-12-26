//! Port of `MarkdownInterface`, `MarkdownRuntime` and the converters of
//! twig/markdown-extra, and the Rust functions of the extension's filters.
//!
//! PHP picks a Markdown library among the installed ones
//! (`DefaultMarkdown`): league/commonmark first. Here `CommonMark` comes
//! from the pulldown-cmark crate, with its default options as
//! `CommonMarkConverter`'s defaults: `CommonMark` only, raw HTML and every
//! link scheme kept. `LeagueMarkdown` and `DefaultMarkdown` both use it;
//! the Parsedown, PHP Markdown and Tempest bindings have no Rust library
//! behind them and are not ported (README.md).
//!
//! Upstream: twig/markdown-extra MarkdownInterface.php MarkdownRuntime.php DefaultMarkdown.php LeagueMarkdown.php

use std::cell::RefCell;
use std::collections::VecDeque;
use std::str;

use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use twig::Error;
use twig::runtime::{Call, R, to_php_string};

use crate::HtmlConverter;
use crate::league::CommonMarkConverter;

/// The class of [`MarkdownRuntime`], for the runtime loaders.
pub const RUNTIME_CLASS: &str = "Twig\\Extra\\Markdown\\MarkdownRuntime";

/// `MarkdownInterface`: Markdown to HTML.
pub trait MarkdownInterface {
    /// `convert($body)`.
    ///
    /// # Errors
    ///
    /// What the library throws.
    fn convert(&self, body: &[u8]) -> Result<Vec<u8>, Error>;
}

/// `LeagueMarkdown`: league/commonmark's converter ([`CommonMarkConverter`],
/// by default with no option and no extension).
#[derive(Debug, Clone, Default)]
pub struct LeagueMarkdown {
    converter: CommonMarkConverter,
}

impl LeagueMarkdown {
    /// `new LeagueMarkdown()`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            converter: CommonMarkConverter::new(PhpArray::new()),
        }
    }

    /// `new LeagueMarkdown($converter)`.
    #[must_use]
    pub const fn with_converter(converter: CommonMarkConverter) -> Self {
        Self { converter }
    }
}

impl MarkdownInterface for LeagueMarkdown {
    fn convert(&self, body: &[u8]) -> Result<Vec<u8>, Error> {
        self.converter.convert(body)
    }
}

/// `DefaultMarkdown`: the first Markdown library installed, here always
/// `CommonMark` ([`LeagueMarkdown`]).
#[derive(Debug, Clone, Default)]
pub struct DefaultMarkdown {
    converter: LeagueMarkdown,
}

impl DefaultMarkdown {
    /// `new DefaultMarkdown()`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            converter: LeagueMarkdown::new(),
        }
    }
}

impl MarkdownInterface for DefaultMarkdown {
    fn convert(&self, body: &[u8]) -> Result<Vec<u8>, Error> {
        self.converter.convert(body)
    }
}

/// `MarkdownRuntime`: the runtime of the `markdown_to_html` filter.
pub struct MarkdownRuntime {
    converter: Box<dyn MarkdownInterface>,
}

impl MarkdownRuntime {
    /// `new MarkdownRuntime($converter)`.
    #[must_use]
    pub fn new(converter: Box<dyn MarkdownInterface>) -> Self {
        Self { converter }
    }

    /// `convert($body)`: the HTML of the Markdown, its common indentation
    /// removed first.
    ///
    /// # Errors
    ///
    /// What the converter throws.
    pub fn convert(&self, body: &[u8]) -> Result<Vec<u8>, Error> {
        self.converter.convert(&strip_common_indentation(body))
    }
}

/// `MarkdownRuntime::stripCommonIndentation()`: removes the spaces and
/// tabs that start every non-blank line.
#[must_use]
pub fn strip_common_indentation(body: &[u8]) -> Vec<u8> {
    let lines: Vec<&[u8]> = body.split(|&b| b == b'\n').collect();
    let mut indent: Option<&[u8]> = None;
    for line in &lines {
        if line
            .iter()
            .all(|&b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\0' | 0x0b))
        {
            continue;
        }
        let line_indent = &line[..line
            .iter()
            .take_while(|&&b| b == b' ' || b == b'\t')
            .count()];
        let Some(current) = indent else {
            indent = Some(line_indent);
            continue;
        };
        let common = current
            .iter()
            .zip(line_indent)
            .take_while(|(a, b)| a == b)
            .count();
        indent = Some(&current[..common]);
        if common == 0 {
            return body.to_vec();
        }
    }
    let Some(indent) = indent.filter(|i| !i.is_empty()) else {
        return body.to_vec();
    };
    lines
        .iter()
        .map(|line| line.strip_prefix(indent).unwrap_or(line))
        .collect::<Vec<_>>()
        .join(&b'\n')
}

/// A `string` parameter of a PHP method, in coercive typing mode.
pub(crate) fn string_parameter(
    value: &Value,
    function: &str,
    position: usize,
    name: &str,
) -> R<Vec<u8>> {
    match value {
        Value::String(s) => Ok(s.as_bytes().to_vec()),
        Value::Int(_) | Value::Float(_) | Value::Bool(_) => {
            Ok(to_php_string(value)?.as_bytes().to_vec())
        }
        Value::Object(o) if o.is_stringable() => Ok(to_php_string(value)?.as_bytes().to_vec()),
        other => Err(Error::exception(
            "TypeError",
            format!(
                "{function}(): Argument #{position} (${name}) must be of type string, {} given",
                other.debug_type()
            ),
        )),
    }
}

/// `[MarkdownRuntime::class, 'convert']`, the `markdown_to_html` filter,
/// on the runtime the environment's runtime loaders give.
pub fn markdown_to_html(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let runtime = call.env.runtime_of::<MarkdownRuntime>(RUNTIME_CLASS)?;
    let body = string_parameter(
        &arguments.into_iter().next().unwrap_or(Value::Null),
        "Twig\\Extra\\Markdown\\MarkdownRuntime::convert",
        1,
        "body",
    )?;
    Ok(Value::String(PhpString::from(runtime.convert(&body)?)))
}

/// `MAX_CACHED_CONVERTERS`.
const MAX_CACHED_CONVERTERS: usize = 100;

thread_local! {
    /// `MarkdownExtension::$converters`: a converter for each serialized
    /// options array, the oldest first, kept for the thread's life as PHP
    /// keeps it for the request's.
    static CONVERTERS: RefCell<VecDeque<(Vec<u8>, HtmlConverter)>> =
        const { RefCell::new(VecDeque::new()) };
}

/// `count(MarkdownExtension::$converters)`.
#[must_use]
pub fn cached_converters() -> usize {
    CONVERTERS.with_borrow(VecDeque::len)
}

/// `MarkdownExtension::htmlToMarkdown($body, $options)`: the filter's
/// options (`hard_break`, `strip_tags`, `remove_nodes 'head style'`) under
/// the given ones.
///
/// # Errors
///
/// `HtmlConverter::convert()`'s `InvalidArgumentException`s.
pub fn html_to_markdown(body: &[u8], options: &PhpArray) -> Result<Vec<u8>, Error> {
    let mut options = options.clone();
    let mut defaults = PhpArray::new();
    defaults.insert("hard_break", Value::Bool(true));
    defaults.insert("strip_tags", Value::Bool(true));
    defaults.insert("remove_nodes", Value::from("head style"));
    options.union(&defaults);
    let key = serialize(&Value::Array(options.clone()))
        .as_bytes()
        .to_vec();
    CONVERTERS.with_borrow_mut(|converters| {
        if let Some((_, converter)) = converters.iter_mut().find(|(k, _)| *k == key) {
            return converter.convert(body).map_err(Error::from);
        }
        if converters.len() >= MAX_CACHED_CONVERTERS {
            converters.pop_front();
        }
        let mut converter = HtmlConverter::new(&options);
        let result = converter.convert(body).map_err(Error::from);
        converters.push_back((key, converter));
        result
    })
}

/// `[MarkdownExtension::class, 'htmlToMarkdown']`, the `html_to_markdown`
/// filter.
pub fn html_to_markdown_filter(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    const FUNCTION: &str = "Twig\\Extra\\Markdown\\MarkdownExtension::htmlToMarkdown";
    let mut arguments = arguments.into_iter();
    let body = string_parameter(
        &arguments.next().unwrap_or(Value::Null),
        FUNCTION,
        1,
        "body",
    )?;
    let options = match arguments.next() {
        None => PhpArray::new(),
        Some(Value::Array(a)) => a,
        Some(other) => {
            return Err(Error::exception(
                "TypeError",
                format!(
                    "{FUNCTION}(): Argument #2 ($options) must be of type array, {} given",
                    other.debug_type()
                ),
            ));
        }
    };
    Ok(Value::String(PhpString::from(html_to_markdown(
        &body, &options,
    )?)))
}
