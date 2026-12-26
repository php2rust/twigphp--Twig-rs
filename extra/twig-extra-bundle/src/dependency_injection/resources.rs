//! Ports of the bundle's Resources/config/*.php service configuration
//! files, and the locator that finds them.
//!
//! The PHP files cannot ship with the port, so each is a Rust function
//! registered on the `PhpFileLoader` under the path upstream's
//! `FileLocator(\dirname(__DIR__).'/Resources/config')` gives it (this
//! crate's directory standing for the bundle's), and [`ResourcesLocator`]
//! finds those names there. As the files do not exist on disk, a
//! container that tracks resources tracks their non-existence (see
//! docs/differences.md).
//!
//! The files pick `service()` or the older `ref()` by which exists; the
//! port has `service()`.
//!
//! Twig source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: twig/extra-bundle Resources/config/cache.php Resources/config/cssinliner.php
//! Upstream: twig/extra-bundle Resources/config/clock.php
//! Upstream: twig/extra-bundle Resources/config/html.php Resources/config/inky.php
//! Upstream: twig/extra-bundle Resources/config/intl.php Resources/config/markdown.php
//! Upstream: twig/extra-bundle Resources/config/string.php Resources/config/suggestor.php
//! Upstream: twig/extra-bundle Resources/config/markdown_league.php
#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names markdown_league.php as sources.sh reads it"
)]

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::file_locator::{FileLocator, FileLocatorInterface};
use symfony_config::{Error as ConfigError, Located};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::exception::Result as DiResult;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};
use symfony_dependency_injection::loader::{ConfigCallable, PhpFile, PhpFileLoader};

/// `\dirname(__DIR__).'/Resources/config'`.
pub const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/Resources/config");

const TAG_AWARE_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapter";
const TAG_AWARE_CACHE_INTERFACE: &str = "Symfony\\Contracts\\Cache\\TagAwareCacheInterface";
const CACHE_INTERFACE: &str = "Symfony\\Contracts\\Cache\\CacheInterface";
const CACHE_ITEM_POOL_INTERFACE: &str = "Psr\\Cache\\CacheItemPoolInterface";

/// A ported configuration file: its callable's body.
type Body = fn(&ContainerConfigurator) -> DiResult<()>;

/// The files, by name, and what each does.
const FILES: &[(&str, Body)] = &[
    ("cache.php", cache),
    ("clock.php", clock),
    ("cssinliner.php", cssinliner),
    ("html.php", html),
    ("inky.php", inky),
    ("intl.php", intl),
    ("markdown.php", markdown),
    ("markdown_league.php", markdown_league),
    ("string.php", string),
    ("suggestor.php", suggestor),
];

/// Registers every file on the loader.
pub fn register(loader: &PhpFileLoader) {
    for &(name, body) in FILES {
        loader.register(
            &format!("{DIR}/{name}"),
            PhpFile::callable(ConfigCallable::new(move |a| body(&a.configurator))),
        );
    }
}

/// `new FileLocator(\dirname(__DIR__).'/Resources/config')`, which finds
/// the ported files although they are not on disk.
#[derive(Debug, Default)]
pub struct ResourcesLocator {
    locator: FileLocator,
}

impl ResourcesLocator {
    pub fn new() -> Self {
        Self {
            locator: FileLocator::new([DIR]),
        }
    }
}

impl FileLocatorInterface for ResourcesLocator {
    fn locate(
        &self,
        name: &[u8],
        current_path: Option<&[u8]>,
        first: bool,
    ) -> Result<Located, ConfigError> {
        if FILES.iter().any(|(file, _)| file.as_bytes() == name) {
            let path = format!("{DIR}/{}", String::from_utf8_lossy(name)).into_bytes();
            return Ok(if first {
                Located::Path(path)
            } else {
                Located::Paths(vec![path])
            });
        }
        self.locator.locate(name, current_path, first)
    }
}

fn extension(container: &ContainerConfigurator, id: &str, class: &str) -> DiResult<()> {
    container
        .services()?
        .set(Some(id), Some(class))?
        .tag("twig.extension", PhpArray::new())?;
    Ok(())
}

fn args(values: impl IntoIterator<Item = Value>) -> PhpArray {
    PhpArray::list(values)
}

/// `Resources/config/cache.php`.
fn cache(container: &ContainerConfigurator) -> DiResult<()> {
    let mut tag = PhpArray::new();
    tag.insert("name", Value::from("twig.cache"));
    container
        .services()?
        .set(
            Some("twig.extension.cache"),
            Some("Twig\\Extra\\Cache\\CacheExtension"),
        )?
        .tag("twig.extension", PhpArray::new())?
        .set(
            Some("twig.runtime.cache"),
            Some("Twig\\Extra\\Cache\\CacheRuntime"),
        )?
        .args(args([service("twig.cache").into()]))?
        .tag("twig.runtime", PhpArray::new())?
        .set(Some("twig.cache"), Some(TAG_AWARE_ADAPTER))?
        .args(args([service(".twig.cache.inner").into()]))?
        .set(Some(".twig.cache.inner"), None)?
        .parent("cache.app")?
        .tag("cache.pool", tag)?
        .alias(
            &format!("{TAG_AWARE_CACHE_INTERFACE} $twigCache"),
            "twig.cache",
        )?
        .alias(
            &format!("{CACHE_INTERFACE} $twigCache"),
            ".twig.cache.inner",
        )?
        .alias(
            &format!("{CACHE_ITEM_POOL_INTERFACE} $twigCache"),
            ".twig.cache.inner",
        )?;
    Ok(())
}

/// `Resources/config/clock.php`.
fn clock(container: &ContainerConfigurator) -> DiResult<()> {
    container
        .services()?
        .set(
            Some("twig.extension.clock"),
            Some("Twig\\Extra\\Clock\\ClockExtension"),
        )?
        .args(args([service("Psr\\Clock\\ClockInterface")
            .null_on_invalid()
            .into()]))?
        .tag("twig.extension", PhpArray::new())?;
    Ok(())
}

/// `Resources/config/cssinliner.php`.
fn cssinliner(container: &ContainerConfigurator) -> DiResult<()> {
    extension(
        container,
        "twig.extension.cssinliner",
        "Twig\\Extra\\CssInliner\\CssInlinerExtension",
    )
}

/// `Resources/config/html.php`.
fn html(container: &ContainerConfigurator) -> DiResult<()> {
    extension(
        container,
        "twig.extension.html",
        "Twig\\Extra\\Html\\HtmlExtension",
    )
}

/// `Resources/config/inky.php`.
fn inky(container: &ContainerConfigurator) -> DiResult<()> {
    extension(
        container,
        "twig.extension.inky",
        "Twig\\Extra\\Inky\\InkyExtension",
    )
}

/// `Resources/config/intl.php`.
fn intl(container: &ContainerConfigurator) -> DiResult<()> {
    extension(
        container,
        "twig.extension.intl",
        "Twig\\Extra\\Intl\\IntlExtension",
    )
}

/// `Resources/config/markdown.php`.
fn markdown(container: &ContainerConfigurator) -> DiResult<()> {
    container
        .services()?
        .set(
            Some("twig.extension.markdown"),
            Some("Twig\\Extra\\Markdown\\MarkdownExtension"),
        )?
        .tag("twig.extension", PhpArray::new())?
        .set(
            Some("twig.runtime.markdown"),
            Some("Twig\\Extra\\Markdown\\MarkdownRuntime"),
        )?
        .args(args([service("twig.markdown.default").into()]))?
        .tag("twig.runtime", PhpArray::new())?
        .set(
            Some("twig.markdown.default"),
            Some("Twig\\Extra\\Markdown\\DefaultMarkdown"),
        )?;
    Ok(())
}

/// `Resources/config/markdown_league.php`.
fn markdown_league(container: &ContainerConfigurator) -> DiResult<()> {
    container
        .services()?
        .set(
            Some("twig.markdown.league_common_mark_converter_factory"),
            Some("Twig\\Extra\\TwigExtraBundle\\LeagueCommonMarkConverterFactory"),
        )?
        .args(args([IteratorArgument::tagged(
            "twig.markdown.league_extension",
            None,
            false,
            Vec::new(),
            false,
        )
        .into()]))?
        .set(
            Some("twig.markdown.league_common_mark_converter"),
            Some("League\\CommonMark\\CommonMarkConverter"),
        )?
        .factory(service(
            "twig.markdown.league_common_mark_converter_factory",
        ))?
        .set(
            Some("twig.markdown.default"),
            Some("Twig\\Extra\\Markdown\\LeagueMarkdown"),
        )?
        .args(args([service(
            "twig.markdown.league_common_mark_converter",
        )
        .into()]))?;
    Ok(())
}

/// `Resources/config/string.php`.
fn string(container: &ContainerConfigurator) -> DiResult<()> {
    extension(
        container,
        "twig.extension.string",
        "Twig\\Extra\\String\\StringExtension",
    )
}

/// `Resources/config/suggestor.php`.
fn suggestor(container: &ContainerConfigurator) -> DiResult<()> {
    container.services()?.set(
        Some("twig.missing_extension_suggestor"),
        Some("Twig\\Extra\\TwigExtraBundle\\MissingExtensionSuggestor"),
    )?;
    Ok(())
}
