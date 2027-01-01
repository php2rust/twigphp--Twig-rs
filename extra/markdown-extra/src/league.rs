//! league/commonmark's `CommonMarkConverter`.
//!
//! What `LeagueMarkdown` and twig/extra-bundle's `LeagueCommonMarkConverterFactory` use of it: `new
//! CommonMarkConverter($config)`,
//! `getEnvironment()->addExtension($extension)` and `convert($markdown)`.
//!
//! The port is php2rust/league--commonmark-rs. Its converter belongs to
//! one thread, and a service container holds a [`CommonMarkConverter`] as
//! a value: this one keeps the configuration and the extensions, and each
//! thread makes league's converter when it converts for the first time.
//!
//! Upstream: none

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_league_commonmark::converter::CommonMarkConverter as LeagueConverter;
use php2rs_league_commonmark::environment::SharedExtension;
use php2rs_league_commonmark::exception::Error as LeagueError;
use php2rs_league_commonmark::extension::attributes::AttributesExtension;
use php2rs_league_commonmark::extension::autolink::AutolinkExtension;
use php2rs_league_commonmark::extension::common_mark::CommonMarkCoreExtension;
use php2rs_league_commonmark::extension::default_attributes::DefaultAttributesExtension;
use php2rs_league_commonmark::extension::description_list::DescriptionListExtension;
use php2rs_league_commonmark::extension::disallowed_raw_html::DisallowedRawHtmlExtension;
use php2rs_league_commonmark::extension::embed::EmbedExtension;
use php2rs_league_commonmark::extension::external_link::ExternalLinkExtension;
use php2rs_league_commonmark::extension::footnote::FootnoteExtension;
use php2rs_league_commonmark::extension::github_flavored_markdown::GithubFlavoredMarkdownExtension;
use php2rs_league_commonmark::extension::heading_permalink::HeadingPermalinkExtension;
use php2rs_league_commonmark::extension::highlight::HighlightExtension;
use php2rs_league_commonmark::extension::inlines_only::InlinesOnlyExtension;
use php2rs_league_commonmark::extension::mention::MentionExtension;
use php2rs_league_commonmark::extension::normalize_headings::NormalizeHeadingsExtension;
use php2rs_league_commonmark::extension::smart_punct::SmartPunctExtension;
use php2rs_league_commonmark::extension::strikethrough::StrikethroughExtension;
use php2rs_league_commonmark::extension::table::TableExtension;
use php2rs_league_commonmark::extension::table_of_contents::TableOfContentsExtension;
use php2rs_league_commonmark::extension::task_list::TaskListExtension;
use twig::Error;

/// `League\CommonMark\CommonMarkConverter`.
pub const COMMON_MARK_CONVERTER: &str = "League\\CommonMark\\CommonMarkConverter";

/// `League\CommonMark\Extension\Strikethrough\StrikethroughExtension`.
pub const STRIKETHROUGH_EXTENSION: &str =
    "League\\CommonMark\\Extension\\Strikethrough\\StrikethroughExtension";

/// The converters a thread keeps, the oldest dropped first.
const MAX_CONVERTERS: usize = 16;

thread_local! {
    /// league's converter of each [`CommonMarkConverter`] this thread
    /// converted with.
    static CONVERTERS: RefCell<VecDeque<(CommonMarkConverter, Rc<LeagueConverter>)>> =
        const { RefCell::new(VecDeque::new()) };
}

/// The namespace of league/commonmark's extensions.
const NAMESPACE: &str = "League\\CommonMark\\Extension\\";

/// `new $class()` of an extension.
type Make = fn() -> SharedExtension;

/// The extensions of league/commonmark, by class without [`NAMESPACE`].
const EXTENSIONS: [(&str, Make); 20] = [
    ("Attributes\\AttributesExtension", || {
        Rc::new(AttributesExtension)
    }),
    ("Autolink\\AutolinkExtension", || Rc::new(AutolinkExtension)),
    ("CommonMark\\CommonMarkCoreExtension", || {
        Rc::new(CommonMarkCoreExtension)
    }),
    ("DefaultAttributes\\DefaultAttributesExtension", || {
        Rc::new(DefaultAttributesExtension)
    }),
    ("DescriptionList\\DescriptionListExtension", || {
        Rc::new(DescriptionListExtension)
    }),
    ("DisallowedRawHtml\\DisallowedRawHtmlExtension", || {
        Rc::new(DisallowedRawHtmlExtension)
    }),
    ("Embed\\EmbedExtension", || Rc::new(EmbedExtension)),
    ("ExternalLink\\ExternalLinkExtension", || {
        Rc::new(ExternalLinkExtension)
    }),
    ("Footnote\\FootnoteExtension", || Rc::new(FootnoteExtension)),
    ("GithubFlavoredMarkdownExtension", || {
        Rc::new(GithubFlavoredMarkdownExtension)
    }),
    ("HeadingPermalink\\HeadingPermalinkExtension", || {
        Rc::new(HeadingPermalinkExtension)
    }),
    ("Highlight\\HighlightExtension", || {
        Rc::new(HighlightExtension)
    }),
    ("InlinesOnly\\InlinesOnlyExtension", || {
        Rc::new(InlinesOnlyExtension)
    }),
    ("Mention\\MentionExtension", || Rc::new(MentionExtension)),
    ("NormalizeHeadings\\NormalizeHeadingsExtension", || {
        Rc::new(NormalizeHeadingsExtension)
    }),
    ("SmartPunct\\SmartPunctExtension", || {
        Rc::new(SmartPunctExtension)
    }),
    ("Strikethrough\\StrikethroughExtension", || {
        Rc::new(StrikethroughExtension)
    }),
    ("Table\\TableExtension", || Rc::new(TableExtension)),
    ("TableOfContents\\TableOfContentsExtension", || {
        Rc::new(TableOfContentsExtension)
    }),
    ("TaskList\\TaskListExtension", || Rc::new(TaskListExtension)),
];

/// `new $class()` of an extension of league/commonmark (`None`: another
/// class). The class is without [`NAMESPACE`].
fn extension(class: &str) -> Option<SharedExtension> {
    EXTENSIONS
        .iter()
        .find(|(name, _)| *name == class)
        .map(|(_, make)| make())
}

/// The classes that [`CommonMarkConverter::add_extension`] takes.
pub fn extension_classes() -> impl Iterator<Item = String> {
    EXTENSIONS
        .iter()
        .map(|(name, _)| format!("{NAMESPACE}{name}"))
}

/// A league exception as the one PHP throws.
fn thrown(error: &LeagueError) -> Error {
    Error::exception(error.class(), error.message().as_bytes().to_vec())
}

/// `CommonMarkConverter`: `CommonMark`, and the extensions added to its
/// environment.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CommonMarkConverter {
    config: PhpArray,
    /// The added extensions' classes, without
    /// `League\CommonMark\Extension\`.
    extensions: Vec<String>,
}

impl CommonMarkConverter {
    /// `new CommonMarkConverter($config)`. As in PHP, a wrong option is
    /// reported by the first conversion.
    #[must_use]
    pub const fn new(config: PhpArray) -> Self {
        Self {
            config,
            extensions: Vec::new(),
        }
    }

    /// `getEnvironment()->addExtension(new $class())`.
    ///
    /// # Errors
    ///
    /// A class that is not an extension of league/commonmark, or its
    /// `FrontMatterExtension`.
    pub fn add_extension(&mut self, class: &str) -> Result<(), Error> {
        let name = class
            .trim_start_matches('\\')
            .strip_prefix(NAMESPACE)
            .filter(|name| extension(name).is_some())
            .ok_or_else(|| {
                Error::exception(
                    "LogicException",
                    format!(
                        "The league/commonmark extension \"{class}\" is not supported by this port."
                    ),
                )
            })?;
        self.extensions.push(name.to_owned());
        Ok(())
    }

    /// `convert($markdown)`: the HTML.
    ///
    /// # Errors
    ///
    /// league's `UnexpectedEncodingException` for input that is not UTF-8,
    /// and its exceptions for a wrong configuration.
    pub fn convert(&self, markdown: &[u8]) -> Result<Vec<u8>, Error> {
        let html = self
            .converter()
            .and_then(|converter| converter.convert(markdown))
            .map_err(|e| thrown(&e))?;
        Ok(html.get_content().as_bytes().to_vec())
    }

    /// This thread's league converter.
    fn converter(&self) -> Result<Rc<LeagueConverter>, LeagueError> {
        let kept = CONVERTERS.with_borrow(|converters| {
            converters
                .iter()
                .find(|(key, _)| key == self)
                .map(|(_, converter)| Rc::clone(converter))
        });
        if let Some(converter) = kept {
            return Ok(converter);
        }
        let converter = LeagueConverter::new(&self.config)?;
        for extension in self.extensions.iter().filter_map(|name| extension(name)) {
            converter.get_environment().add_extension(extension)?;
        }
        let converter = Rc::new(converter);
        CONVERTERS.with_borrow_mut(|converters| {
            if converters.len() >= MAX_CONVERTERS {
                converters.pop_front();
            }
            converters.push_back((self.clone(), Rc::clone(&converter)));
        });
        Ok(converter)
    }
}
