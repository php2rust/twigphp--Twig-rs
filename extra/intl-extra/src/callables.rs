//! `IntlExtension::getFilters()` and `getFunctions()`.
//!
//! The callables and the Rust functions compiled templates call for
//! them. The build script includes this file too, to compile the test
//! templates with the extension's callables.
//!
//! Upstream: twig/intl-extra IntlExtension.php

use twig::util::callable_arguments::Parameter;
use twig::{Attr, TwigCallable};

/// `getFilters()`.
#[expect(
    clippy::too_many_lines,
    reason = "upstream's list, one entry per filter"
)]
pub fn filters() -> Vec<TwigCallable> {
    vec![
        TwigCallable::filter(
            "country_name",
            Some("[Twig\\Extra\\Intl\\IntlExtension, getCountryName]"),
        )
        .rust(
            "::twig_intl_extra::runtime::country_name",
            vec![
                Parameter::required("country"),
                Parameter::optional_null("locale"),
            ],
        ),
        TwigCallable::filter(
            "currency_name",
            Some("[Twig\\Extra\\Intl\\IntlExtension, getCurrencyName]"),
        )
        .rust(
            "::twig_intl_extra::runtime::currency_name",
            vec![
                Parameter::required("currency"),
                Parameter::optional_null("locale"),
            ],
        ),
        TwigCallable::filter(
            "currency_symbol",
            Some("[Twig\\Extra\\Intl\\IntlExtension, getCurrencySymbol]"),
        )
        .rust(
            "::twig_intl_extra::runtime::currency_symbol",
            vec![
                Parameter::required("currency"),
                Parameter::optional_null("locale"),
            ],
        ),
        TwigCallable::filter(
            "language_name",
            Some("[Twig\\Extra\\Intl\\IntlExtension, getLanguageName]"),
        )
        .rust(
            "::twig_intl_extra::runtime::language_name",
            vec![
                Parameter::required("language"),
                Parameter::optional_null("locale"),
            ],
        ),
        TwigCallable::filter(
            "locale_name",
            Some("[Twig\\Extra\\Intl\\IntlExtension, getLocaleName]"),
        )
        .rust(
            "::twig_intl_extra::runtime::locale_name",
            vec![
                Parameter::required("data"),
                Parameter::optional_null("locale"),
            ],
        ),
        TwigCallable::filter(
            "timezone_name",
            Some("[Twig\\Extra\\Intl\\IntlExtension, getTimezoneName]"),
        )
        .rust(
            "::twig_intl_extra::runtime::timezone_name",
            vec![
                Parameter::required("timezone"),
                Parameter::optional_null("locale"),
            ],
        ),
        TwigCallable::filter(
            "format_currency",
            Some("[Twig\\Extra\\Intl\\IntlExtension, formatCurrency]"),
        )
        .rust(
            "::twig_intl_extra::runtime::format_currency",
            vec![
                Parameter::required("amount"),
                Parameter::required("currency"),
                Parameter::array_default("attrs"),
                Parameter::optional_null("locale"),
            ],
        ),
        TwigCallable::filter(
            "format_number",
            Some("[Twig\\Extra\\Intl\\IntlExtension, formatNumber]"),
        )
        .rust(
            "::twig_intl_extra::runtime::format_number",
            vec![
                Parameter::required("number"),
                Parameter::array_default("attrs"),
                Parameter::with_default("style", Attr::str("decimal")),
                Parameter::with_default("type", Attr::str("default")),
                Parameter::optional_null("locale"),
            ],
        ),
        TwigCallable::filter(
            "format_*_number",
            Some("[Twig\\Extra\\Intl\\IntlExtension, formatNumberStyle]"),
        )
        .rust(
            "::twig_intl_extra::runtime::format_number_style",
            vec![
                Parameter::required("style"),
                Parameter::required("number"),
                Parameter::array_default("attrs"),
                Parameter::with_default("type", Attr::str("default")),
                Parameter::optional_null("locale"),
            ],
        ),
        TwigCallable::filter(
            "format_datetime",
            Some("[Twig\\Extra\\Intl\\IntlExtension, formatDateTime]"),
        )
        .rust(
            "::twig_intl_extra::runtime::format_datetime",
            vec![
                Parameter::required("env"),
                Parameter::required("date"),
                Parameter::optional_null("dateFormat"),
                Parameter::optional_null("timeFormat"),
                Parameter::with_default("pattern", Attr::str("")),
                Parameter::optional_null("timezone"),
                Parameter::optional_null("calendar"),
                Parameter::optional_null("locale"),
            ],
        )
        .needs_environment(),
        TwigCallable::filter(
            "format_date",
            Some("[Twig\\Extra\\Intl\\IntlExtension, formatDate]"),
        )
        .rust(
            "::twig_intl_extra::runtime::format_date",
            vec![
                Parameter::required("env"),
                Parameter::required("date"),
                Parameter::optional_null("dateFormat"),
                Parameter::with_default("pattern", Attr::str("")),
                Parameter::optional_null("timezone"),
                Parameter::optional_null("calendar"),
                Parameter::optional_null("locale"),
            ],
        )
        .needs_environment(),
        TwigCallable::filter(
            "format_time",
            Some("[Twig\\Extra\\Intl\\IntlExtension, formatTime]"),
        )
        .rust(
            "::twig_intl_extra::runtime::format_time",
            vec![
                Parameter::required("env"),
                Parameter::required("date"),
                Parameter::optional_null("timeFormat"),
                Parameter::with_default("pattern", Attr::str("")),
                Parameter::optional_null("timezone"),
                Parameter::optional_null("calendar"),
                Parameter::optional_null("locale"),
            ],
        )
        .needs_environment(),
        TwigCallable::filter(
            "format_list",
            Some("[Twig\\Extra\\Intl\\IntlExtension, formatList]"),
        )
        .rust(
            "::twig_intl_extra::runtime::format_list",
            vec![
                Parameter::required("strings"),
                Parameter::with_default("type", Attr::str("and")),
                Parameter::with_default("width", Attr::str("wide")),
                Parameter::optional_null("locale"),
            ],
        ),
    ]
}

/// `getFunctions()`.
pub fn functions() -> Vec<TwigCallable> {
    vec![
        TwigCallable::function(
            "country_timezones",
            Some("[Twig\\Extra\\Intl\\IntlExtension, getCountryTimezones]"),
        )
        .rust(
            "::twig_intl_extra::runtime::country_timezones",
            vec![Parameter::required("country")],
        ),
        TwigCallable::function(
            "language_names",
            Some("[Twig\\Extra\\Intl\\IntlExtension, getLanguageNames]"),
        )
        .rust(
            "::twig_intl_extra::runtime::language_names",
            vec![Parameter::optional_null("locale")],
        ),
        TwigCallable::function(
            "script_names",
            Some("[Twig\\Extra\\Intl\\IntlExtension, getScriptNames]"),
        )
        .rust(
            "::twig_intl_extra::runtime::script_names",
            vec![Parameter::optional_null("locale")],
        ),
        TwigCallable::function(
            "country_names",
            Some("[Twig\\Extra\\Intl\\IntlExtension, getCountryNames]"),
        )
        .rust(
            "::twig_intl_extra::runtime::country_names",
            vec![Parameter::optional_null("locale")],
        ),
        TwigCallable::function(
            "locale_names",
            Some("[Twig\\Extra\\Intl\\IntlExtension, getLocaleNames]"),
        )
        .rust(
            "::twig_intl_extra::runtime::locale_names",
            vec![Parameter::optional_null("locale")],
        ),
        TwigCallable::function(
            "currency_names",
            Some("[Twig\\Extra\\Intl\\IntlExtension, getCurrencyNames]"),
        )
        .rust(
            "::twig_intl_extra::runtime::currency_names",
            vec![Parameter::optional_null("locale")],
        ),
        TwigCallable::function(
            "timezone_names",
            Some("[Twig\\Extra\\Intl\\IntlExtension, getTimezoneNames]"),
        )
        .rust(
            "::twig_intl_extra::runtime::timezone_names",
            vec![Parameter::optional_null("locale")],
        ),
        // localized comparison
        TwigCallable::function(
            "collate",
            Some("[Twig\\Extra\\Intl\\IntlExtension, collate]"),
        )
        .rust(
            "::twig_intl_extra::runtime::collate",
            vec![
                Parameter::required("a"),
                Parameter::required("b"),
                Parameter::optional_null("locale"),
            ],
        ),
    ]
}
