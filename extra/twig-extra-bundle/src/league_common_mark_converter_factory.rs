//! Port of Twig\Extra\TwigExtraBundle\LeagueCommonMarkConverterFactory.php:
//! the `twig.markdown.league_common_mark_converter` service's factory,
//! which makes league/commonmark's `CommonMarkConverter` with the bundle's
//! `commonmark` options and adds the `twig.markdown.league_extension`
//! services to its environment.
//!
//! The extensions are given by class (league's extensions are stateless
//! objects); the converter is twig/markdown-extra's
//! [`CommonMarkConverter`], which supports what it records from league.
//!
//! Upstream: twig/extra-bundle LeagueCommonMarkConverterFactory.php

use php_value::PhpArray;
use twig::Error;
use twig_markdown_extra::CommonMarkConverter;

/// `Twig\Extra\TwigExtraBundle\LeagueCommonMarkConverterFactory`.
pub const LEAGUE_COMMON_MARK_CONVERTER_FACTORY: &str =
    "Twig\\Extra\\TwigExtraBundle\\LeagueCommonMarkConverterFactory";

/// `LeagueCommonMarkConverterFactory`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LeagueCommonMarkConverterFactory {
    /// The extensions' classes, in the order they are added.
    extensions: Vec<String>,
    config: PhpArray,
}

impl LeagueCommonMarkConverterFactory {
    /// `new LeagueCommonMarkConverterFactory($extensions, $config)`.
    pub fn new(extensions: impl IntoIterator<Item = String>, config: PhpArray) -> Self {
        Self {
            extensions: extensions.into_iter().collect(),
            config,
        }
    }

    /// `__invoke()`: `new CommonMarkConverter($config)`, then
    /// `getEnvironment()->addExtension()` for each extension.
    ///
    /// # Errors
    ///
    /// What the converter refuses: an option or an extension it does not
    /// support.
    pub fn invoke(&self) -> Result<CommonMarkConverter, Error> {
        let mut converter = CommonMarkConverter::new(&self.config)?;

        for extension in &self.extensions {
            converter.add_extension(extension)?;
        }

        Ok(converter)
    }
}
