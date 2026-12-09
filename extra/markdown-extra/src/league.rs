//! league/commonmark's `CommonMarkConverter`, on the pulldown-cmark crate.
//!
//! As `LeagueMarkdown` and twig/extra-bundle's
//! `LeagueCommonMarkConverterFactory` use it: `new
//! CommonMarkConverter($config)`, `getEnvironment()->addExtension($extension)`
//! and `convert($markdown)`. `CommonMark` is pulldown-cmark's with no
//! option set; league's
//! `StrikethroughExtension` is its `ENABLE_STRIKETHROUGH` (`~~text~~` and
//! `~text~` as `<del>`), which gives league 2.10.3's HTML on every
//! recorded input (`tests/data/league_commonmark.json`). The other
//! extensions and the configuration options have no recorded equivalent
//! here: they are refused, not approximated.
//!
//! Upstream: none

use php_value::PhpArray;
use pulldown_cmark::{Options, Parser, html};
use twig::Error;

/// `League\CommonMark\CommonMarkConverter`.
pub const COMMON_MARK_CONVERTER: &str = "League\\CommonMark\\CommonMarkConverter";

/// `League\CommonMark\Extension\Strikethrough\StrikethroughExtension`.
pub const STRIKETHROUGH_EXTENSION: &str =
    "League\\CommonMark\\Extension\\Strikethrough\\StrikethroughExtension";

/// `CommonMarkConverter`: `CommonMark`, and the extensions added to its
/// environment.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CommonMarkConverter {
    strikethrough: bool,
}

impl CommonMarkConverter {
    /// `new CommonMarkConverter()`.
    pub const DEFAULT: Self = Self {
        strikethrough: false,
    };

    /// `new CommonMarkConverter($config)`. Only the default configuration
    /// (`[]`) is supported.
    ///
    /// # Errors
    ///
    /// A configuration option: none is ported.
    pub fn new(config: &PhpArray) -> Result<Self, Error> {
        if let Some((key, _)) = config.iter().next() {
            return Err(Error::exception(
                "LogicException",
                format!(
                    "The \"{}\" option of league/commonmark's CommonMarkConverter is not supported by this port.",
                    String::from_utf8_lossy(&key.bytes())
                ),
            ));
        }
        Ok(Self::default())
    }

    /// `getEnvironment()->addExtension(new $class())`.
    ///
    /// # Errors
    ///
    /// An extension other than `StrikethroughExtension`.
    pub fn add_extension(&mut self, class: &str) -> Result<(), Error> {
        if class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(STRIKETHROUGH_EXTENSION)
        {
            self.strikethrough = true;
            return Ok(());
        }
        Err(Error::exception(
            "LogicException",
            format!("The league/commonmark extension \"{class}\" is not supported by this port."),
        ))
    }

    /// `convert($markdown)`: the HTML.
    ///
    /// # Errors
    ///
    /// league's `UnexpectedEncodingException` for input that is not UTF-8.
    pub fn convert(self, markdown: &[u8]) -> Result<Vec<u8>, Error> {
        let Ok(text) = str::from_utf8(markdown) else {
            return Err(Error::exception(
                "League\\CommonMark\\Exception\\UnexpectedEncodingException",
                "Unexpected encoding - UTF-8 or ASCII was expected",
            ));
        };
        let mut options = Options::empty();
        if self.strikethrough {
            options.insert(Options::ENABLE_STRIKETHROUGH);
        }
        let mut out = String::with_capacity(text.len() + text.len() / 4);
        html::push_html(&mut out, Parser::new_ext(text, options));
        Ok(out.into_bytes())
    }
}
