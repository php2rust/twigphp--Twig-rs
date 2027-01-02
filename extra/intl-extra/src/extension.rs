//! Port of `IntlExtension`: its callables and its bounded caches of date
//! and number formatters.
//!
//! Upstream: twig/intl-extra IntlExtension.php

use std::any::Any;
use std::cell::{Ref, RefCell};
use std::collections::{HashMap, VecDeque};
use std::fmt::Debug;
use std::rc::Rc;

use php_ext_intl::{IntlCalendar, IntlDateFormatter, NumberFormatter};
use php2rs_compatibility_tools::intl::Collator;
use php2rs_compatibility_tools::value::PhpArray;
use twig::extension::Extension;
use twig::interpreter::functions::NamedFunction;
use twig::{TwigCallable, named_functions};

use crate::callables;

/// The extension's class.
pub const EXTENSION: &str = "Twig\\Extra\\Intl\\IntlExtension";

/// `MAX_CACHED_FORMATTERS`: the formatters kept, the oldest dropped first.
pub const MAX_CACHED_FORMATTERS: usize = 100;

/// `MAX_CACHED_FORMATTER_HASH_LENGTH`: a formatter with a longer key is
/// not kept.
pub const MAX_CACHED_FORMATTER_HASH_LENGTH: usize = 4096;

/// The date formatter prototype: what `IntlExtension` reads from it.
///
/// `RefCell<IntlDateFormatter>` is one, with `IntlDateFormatter`'s
/// getters; a type that overrides some of them is what PHP code gets with
/// a subclass of `IntlDateFormatter` (`None` is PHP's `false`).
pub trait DateFormatterPrototype: Debug {
    /// The prototype.
    fn formatter(&self) -> Ref<'_, IntlDateFormatter>;

    /// `getLocale()`.
    fn get_locale(&self) -> Option<String> {
        Some(self.formatter().get_locale().to_owned())
    }

    /// `getDateType()`.
    fn get_date_type(&self) -> Option<i32> {
        Some(self.formatter().get_date_type())
    }

    /// `getTimeType()`.
    fn get_time_type(&self) -> Option<i32> {
        Some(self.formatter().get_time_type())
    }

    /// `getCalendar()`.
    fn get_calendar(&self) -> Option<i32> {
        self.formatter().get_calendar()
    }

    /// `getCalendarObject()`.
    fn get_calendar_object(&self) -> Option<IntlCalendar> {
        Some(self.formatter().get_calendar_object())
    }

    /// `getPattern()`.
    fn get_pattern(&self) -> Option<String> {
        Some(self.formatter().get_pattern().to_owned())
    }
}

impl DateFormatterPrototype for RefCell<IntlDateFormatter> {
    fn formatter(&self) -> Ref<'_, IntlDateFormatter> {
        self.borrow()
    }
}

/// `IntlExtension`: `new IntlExtension()`, or with formatter prototypes,
/// [`IntlExtension::with_prototypes`].
#[derive(Debug, Default)]
pub struct IntlExtension {
    /// `$dateFormatters`: by `locale|dateType|timeType|zone|calendar|pattern`.
    date_formatters: RefCell<VecDeque<(String, Rc<IntlDateFormatter>)>>,
    /// `$numberFormatters`: by `locale|style|attrs|textAttrs|symbols`.
    /// Each call sets its attributes on the cached formatter again.
    number_formatters: RefCell<VecDeque<NumberEntry>>,
    /// `$dateFormatterPrototype`.
    date_prototype: Option<Rc<dyn DateFormatterPrototype>>,
    /// `$numberFormatterPrototype`.
    number_prototype: Option<Rc<RefCell<NumberFormatter>>>,
    /// `$prototypePatterns`: the pattern to use for a prototype's pattern
    /// (`""` for the one ICU derives).
    prototype_patterns: RefCell<HashMap<String, String>>,
    /// `$prototypeNumberSettings`: by locale.
    prototype_number_settings: RefCell<HashMap<String, Rc<NumberSettings>>>,
    /// `$collators`: by locale.
    collators: RefCell<VecDeque<(String, Rc<Collator>)>>,
}

/// The settings of a number formatter by name: the attributes, the text
/// attributes and the symbols, and, for the number prototype's, its style.
#[derive(Debug, Clone, Default)]
pub struct NumberSettings {
    pub attrs: PhpArray,
    pub text_attrs: PhpArray,
    pub symbols: PhpArray,
    pub style: &'static str,
}

/// A cached number formatter and its key.
type NumberEntry = (String, Rc<RefCell<NumberFormatter>>);

/// The cached value for a key, or a new one made by `make` and cached (the
/// oldest dropped once there are [`MAX_CACHED_FORMATTERS`]).
fn cached<T, E>(
    cache: &RefCell<VecDeque<(String, Rc<T>)>>,
    key: &str,
    make: impl FnOnce() -> Result<T, E>,
) -> Result<Rc<T>, E> {
    if let Some((_, f)) = cache.borrow().iter().find(|(k, _)| k == key) {
        return Ok(Rc::clone(f));
    }
    let formatter = Rc::new(make()?);
    if key.len() > MAX_CACHED_FORMATTER_HASH_LENGTH {
        return Ok(formatter);
    }
    let mut cache = cache.borrow_mut();
    if cache.len() >= MAX_CACHED_FORMATTERS {
        cache.pop_front();
    }
    cache.push_back((key.to_owned(), Rc::clone(&formatter)));
    Ok(formatter)
}

impl IntlExtension {
    /// `new IntlExtension()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `new IntlExtension($dateFormatterPrototype,
    /// $numberFormatterPrototype)`: the formatters take what the filters
    /// are not given from the prototypes, read at each call (a prototype
    /// changed later applies).
    #[must_use]
    pub fn with_prototypes(
        date: Option<Rc<dyn DateFormatterPrototype>>,
        number: Option<Rc<RefCell<NumberFormatter>>>,
    ) -> Self {
        Self {
            date_prototype: date,
            number_prototype: number,
            ..Self::default()
        }
    }

    /// The date formatter prototype.
    #[must_use]
    pub fn date_prototype(&self) -> Option<&dyn DateFormatterPrototype> {
        self.date_prototype.as_deref()
    }

    /// The number formatter prototype.
    #[must_use]
    pub const fn number_prototype(&self) -> Option<&Rc<RefCell<NumberFormatter>>> {
        self.number_prototype.as_ref()
    }

    /// `$this->prototypePatterns[$pattern] ??= make()`.
    ///
    /// # Errors
    ///
    /// What `make` returns.
    pub fn prototype_pattern<E>(
        &self,
        pattern: &str,
        make: impl FnOnce() -> Result<String, E>,
    ) -> Result<String, E> {
        if let Some(p) = self.prototype_patterns.borrow().get(pattern) {
            return Ok(p.clone());
        }
        let p = make()?;
        self.prototype_patterns
            .borrow_mut()
            .insert(pattern.to_owned(), p.clone());
        Ok(p)
    }

    /// `$this->prototypeNumberSettings[$locale] ??= make()`.
    ///
    /// # Errors
    ///
    /// What `make` returns.
    pub fn prototype_number_settings<E>(
        &self,
        locale: &str,
        make: impl FnOnce() -> Result<NumberSettings, E>,
    ) -> Result<Rc<NumberSettings>, E> {
        if let Some(settings) = self.prototype_number_settings.borrow().get(locale) {
            return Ok(Rc::clone(settings));
        }
        let settings = Rc::new(make()?);
        self.prototype_number_settings
            .borrow_mut()
            .insert(locale.to_owned(), Rc::clone(&settings));
        Ok(settings)
    }

    /// The cached collator of a locale, or a new one made by `make` and
    /// cached, as [`Self::date_formatter`].
    ///
    /// # Errors
    ///
    /// What `make` returns.
    pub fn collator<E>(
        &self,
        locale: &str,
        make: impl FnOnce() -> Result<Collator, E>,
    ) -> Result<Rc<Collator>, E> {
        cached(&self.collators, locale, make)
    }

    /// The number of cached collators.
    #[must_use]
    pub fn cached_collators(&self) -> usize {
        self.collators.borrow().len()
    }

    /// The cached formatter for a key, or a new one made by `make` and
    /// cached (the oldest dropped once there are
    /// [`MAX_CACHED_FORMATTERS`]).
    ///
    /// # Errors
    ///
    /// What `make` returns.
    pub fn date_formatter<E>(
        &self,
        key: &str,
        make: impl FnOnce() -> Result<IntlDateFormatter, E>,
    ) -> Result<Rc<IntlDateFormatter>, E> {
        cached(&self.date_formatters, key, make)
    }

    /// The cached number formatter for a key, or a new one made by `make`
    /// and cached, as [`Self::date_formatter`].
    ///
    /// # Errors
    ///
    /// What `make` returns.
    pub fn number_formatter<E>(
        &self,
        key: &str,
        make: impl FnOnce() -> Result<NumberFormatter, E>,
    ) -> Result<Rc<RefCell<NumberFormatter>>, E> {
        cached(&self.number_formatters, key, || make().map(RefCell::new))
    }

    /// The number of cached number formatters.
    #[must_use]
    pub fn cached_number_formatters(&self) -> usize {
        self.number_formatters.borrow().len()
    }

    /// The number of cached date formatters.
    #[must_use]
    pub fn cached_date_formatters(&self) -> usize {
        self.date_formatters.borrow().len()
    }
}

impl Extension for IntlExtension {
    fn name(&self) -> &'static str {
        EXTENSION
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        named_functions!(
            "::twig_intl_extra::runtime",
            crate::runtime,
            [
                collate,
                country_name,
                country_names,
                country_timezones,
                currency_name,
                currency_names,
                currency_symbol,
                format_currency,
                format_date,
                format_datetime,
                format_list,
                format_number,
                format_number_style,
                format_time,
                language_name,
                language_names,
                locale_name,
                locale_names,
                script_names,
                timezone_name,
                timezone_names
            ]
        )
    }

    fn filters(&self) -> Vec<TwigCallable> {
        callables::filters()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        callables::functions()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}
