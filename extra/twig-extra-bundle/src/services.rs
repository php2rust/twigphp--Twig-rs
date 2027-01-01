//! The run-time classes of the services that the bundle's configuration
//! files define, for the container: the extensions of the extra packages
//! and the Markdown services.
//!
//! The extension of a package needs the Cargo feature with the package's
//! name (`html`, `intl`, `string`, `inky`, `cssinliner`, `cache`), as the
//! PHP bundle needs the package to be installed.
//!
//! Upstream: none
#![expect(
    clippy::disallowed_types,
    reason = "the container shares its services as Arc; twig shares runtimes and extensions as Rc"
)]

use std::any::Any;
use std::borrow::Cow;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_twig_bridge::service::{ExtensionObject, RuntimeObject};
use twig::extension::Extension;
use twig::runtime_loader::Runtime;
#[cfg(feature = "cache")]
use twig_cache_extra::extension::{CacheExtension, EXTENSION as CACHE_EXTENSION};
#[cfg(feature = "cssinliner")]
use twig_cssinliner_extra::extension::{CssInlinerExtension, EXTENSION as CSS_INLINER_EXTENSION};
#[cfg(feature = "html")]
use twig_html_extra::HtmlExtension;
#[cfg(feature = "inky")]
use twig_inky_extra::extension::{EXTENSION as INKY_EXTENSION, InkyExtension};
#[cfg(feature = "intl")]
use twig_intl_extra::IntlExtension;
use twig_markdown_extra::league::{COMMON_MARK_CONVERTER, CommonMarkConverter, extension_classes};
use twig_markdown_extra::runtime::RUNTIME_CLASS as MARKDOWN_RUNTIME;
use twig_markdown_extra::{
    DefaultMarkdown, LeagueMarkdown, MarkdownExtension, MarkdownInterface, MarkdownRuntime,
};
#[cfg(feature = "string")]
use twig_string_extra::StringExtension;

use crate::{LEAGUE_COMMON_MARK_CONVERTER_FACTORY, LeagueCommonMarkConverterFactory};

const DEFAULT_MARKDOWN: &str = "Twig\\Extra\\Markdown\\DefaultMarkdown";
const LEAGUE_MARKDOWN: &str = "Twig\\Extra\\Markdown\\LeagueMarkdown";
const MARKDOWN_EXTENSION: &str = "Twig\\Extra\\Markdown\\MarkdownExtension";
#[cfg(feature = "html")]
const HTML_EXTENSION: &str = "Twig\\Extra\\Html\\HtmlExtension";
#[cfg(feature = "intl")]
const INTL_EXTENSION: &str = "Twig\\Extra\\Intl\\IntlExtension";
#[cfg(feature = "string")]
const STRING_EXTENSION: &str = "Twig\\Extra\\String\\StringExtension";

/// A Markdown service: an extension of league/commonmark, the converter
/// factory, the converter, and the converters of the package.
struct Service {
    class: Cow<'static, str>,
    inner: Arc<dyn Any + Send + Sync>,
}

impl fmt::Debug for Service {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Service")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

/// `new DefaultMarkdown()`, which the runtime makes for its thread.
#[derive(Clone, Copy)]
struct DefaultConverter;

impl Service {
    fn value<T: Any + Send + Sync>(class: impl Into<Cow<'static, str>>, inner: T) -> Value {
        Value::new_object(Self {
            class: class.into(),
            inner: Arc::new(inner),
        })
    }

    fn of<T: Any + Clone>(value: &Value) -> Option<T> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .and_then(|service| service.inner.downcast_ref::<T>())
            .cloned()
    }
}

impl PhpObject for Service {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        if self.class == LEAGUE_COMMON_MARK_CONVERTER_FACTORY {
            vec!["__invoke".to_owned()]
        } else {
            Vec::new()
        }
    }

    /// `LeagueCommonMarkConverterFactory::__invoke()`.
    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("__invoke") {
            return None;
        }
        let factory = self
            .inner
            .downcast_ref::<Arc<LeagueCommonMarkConverterFactory>>()?;
        Some(
            factory
                .invoke()
                .map(|converter| Self::value(COMMON_MARK_CONVERTER, converter))
                .map_err(|e| {
                    Thrown::new(
                        e.class(),
                        String::from_utf8_lossy(e.message()).into_owned(),
                        0,
                    )
                }),
        )
    }
}

/// The `position`th constructor argument.
fn argument(arguments: &PhpArray, position: i64) -> Value {
    arguments
        .get(&Key::Int(position))
        .cloned()
        .unwrap_or(Value::Null)
}

/// The classes of the services of a `tagged_iterator` argument.
fn tagged_classes(value: &Value) -> Result<Vec<String>> {
    let services = match value {
        Value::Array(array) => array.values().cloned().collect(),
        Value::Object(object) => match object.downcast_ref::<RewindableGenerator>() {
            Some(generator) => generator
                .get_iterator()
                .map(|pair| pair.map(|(_, service)| service))
                .collect::<Result<Vec<_>>>()?,
            None => Vec::new(),
        },
        _ => Vec::new(),
    };
    Ok(services
        .iter()
        .filter_map(|service| service.as_object().map(|object| object.class().to_owned()))
        .collect())
}

/// PHP's `TypeError` for argument #1 of the constructor of `class`.
fn refused(class: &str, expected: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #1 ($converter) must be of type {expected}, {} given",
            given.debug_type()
        ),
    )
}

/// The extension that `make` makes, when the environment first needs it.
fn extension<T: Extension + 'static>(class: &'static str, make: fn() -> T) -> Value {
    ExtensionObject::value(class, move || {
        let extension: Rc<dyn Extension> = Rc::new(make());
        Ok(extension)
    })
}

/// The Markdown runtime with the converter that `make` makes.
fn markdown_runtime<T: MarkdownInterface + 'static>(
    make: impl Fn() -> T + Send + Sync + 'static,
) -> Value {
    RuntimeObject::value(MARKDOWN_RUNTIME, move || {
        let runtime: Runtime = Rc::new(MarkdownRuntime::new(Box::new(make())));
        Ok(runtime)
    })
}

/// Gives `class` of `registry` its constructor, and declares it when it is
/// not there.
fn add(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// `markdown.php` and `markdown_league.php`, and the extensions that an
/// application tags with `twig.markdown.league_extension`.
fn register_markdown(registry: &mut ClassRegistry) {
    for class in extension_classes() {
        add(registry, &class.clone(), move |_| {
            Ok(Service::value(class.clone(), ()))
        });
    }
    // new LeagueCommonMarkConverterFactory($extensions, $config)
    add(
        registry,
        LEAGUE_COMMON_MARK_CONVERTER_FACTORY,
        |arguments| {
            let extensions = tagged_classes(&argument(arguments, 0))?;
            let config = argument(arguments, 1)
                .as_array()
                .cloned()
                .unwrap_or_default();
            Ok(Service::value(
                LEAGUE_COMMON_MARK_CONVERTER_FACTORY,
                Arc::new(LeagueCommonMarkConverterFactory::new(extensions, config)),
            ))
        },
    );
    // new LeagueMarkdown($converter)
    add(registry, LEAGUE_MARKDOWN, |arguments| {
        let given = argument(arguments, 0);
        let markdown = match &given {
            Value::Null => LeagueMarkdown::new(),
            converter => LeagueMarkdown::with_converter(
                Service::of::<CommonMarkConverter>(converter).ok_or_else(|| {
                    refused(
                        LEAGUE_MARKDOWN,
                        "?League\\CommonMark\\MarkdownConverter",
                        &given,
                    )
                })?,
            ),
        };
        Ok(Service::value(LEAGUE_MARKDOWN, markdown))
    });
    add(registry, DEFAULT_MARKDOWN, |_| {
        Ok(Service::value(DEFAULT_MARKDOWN, DefaultConverter))
    });
    // new MarkdownRuntime($converter)
    add(registry, MARKDOWN_RUNTIME, |arguments| {
        let converter = argument(arguments, 0);
        if let Some(markdown) = Service::of::<LeagueMarkdown>(&converter) {
            return Ok(markdown_runtime(move || markdown.clone()));
        }
        if Service::of::<DefaultConverter>(&converter).is_some() {
            return Ok(markdown_runtime(DefaultMarkdown::new));
        }
        Err(refused(
            MARKDOWN_RUNTIME,
            "Twig\\Extra\\Markdown\\MarkdownInterface",
            &converter,
        ))
    });
    add(registry, MARKDOWN_EXTENSION, |_| {
        Ok(extension(MARKDOWN_EXTENSION, || MarkdownExtension))
    });
}

/// Declares to `registry` the constructors of the run-time services.
///
/// The clock extension and the runtime of the `cache` tag have none: an
/// application that uses them registers them itself.
pub fn register_classes(registry: &mut ClassRegistry) {
    register_markdown(registry);
    #[cfg(feature = "cache")]
    add(registry, CACHE_EXTENSION, |_| {
        Ok(extension(CACHE_EXTENSION, CacheExtension::new))
    });
    #[cfg(feature = "cssinliner")]
    add(registry, CSS_INLINER_EXTENSION, |_| {
        Ok(extension(CSS_INLINER_EXTENSION, CssInlinerExtension::new))
    });
    #[cfg(feature = "html")]
    add(registry, HTML_EXTENSION, |_| {
        Ok(extension(HTML_EXTENSION, || HtmlExtension::new(None)))
    });
    #[cfg(feature = "inky")]
    add(registry, INKY_EXTENSION, |_| {
        Ok(extension(INKY_EXTENSION, InkyExtension::new))
    });
    #[cfg(feature = "intl")]
    add(registry, INTL_EXTENSION, |_| {
        Ok(extension(INTL_EXTENSION, IntlExtension::new))
    });
    #[cfg(feature = "string")]
    add(registry, STRING_EXTENSION, |_| {
        Ok(extension(STRING_EXTENSION, StringExtension::new))
    });
}
