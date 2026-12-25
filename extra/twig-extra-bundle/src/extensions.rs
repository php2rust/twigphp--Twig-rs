//! `Extensions`: the catalog of the Twig extra packages, their filters,
//! functions and tags, for [`crate::MissingExtensionSuggestor`].
//!
//! Upstream: twig/extra-bundle Extensions.php

/// An entry of `Extensions::EXTENSIONS`: an extra package and what it
/// adds to the template language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatalogEntry {
    /// The key and `name`, e.g. `markdown`.
    pub name: &'static str,
    /// The extension's class.
    pub class: &'static str,
    /// The extension's short class name, as the suggestions name it.
    pub class_name: &'static str,
    /// The Composer package.
    pub package: &'static str,
    /// The filters the package adds.
    pub filters: &'static [&'static str],
    /// The functions the package adds.
    pub functions: &'static [&'static str],
    /// The tags the package adds.
    pub tags: &'static [&'static str],
}

/// `Extensions`.
pub struct Extensions;

impl Extensions {
    /// `EXTENSIONS`, in its order. Private in PHP; upstream's tests read
    /// it by reflection.
    pub const EXTENSIONS: &'static [CatalogEntry] = &[
        CatalogEntry {
            name: "cache",
            class: r"Twig\Extra\Cache\CacheExtension",
            class_name: "CacheExtension",
            package: "twig/cache-extra",
            filters: &[],
            functions: &[],
            tags: &["cache"],
        },
        CatalogEntry {
            name: "clock",
            class: r"Twig\Extra\Clock\ClockExtension",
            class_name: "ClockExtension",
            package: "twig/clock-extra",
            filters: &[],
            functions: &["now", "today"],
            tags: &[],
        },
        CatalogEntry {
            name: "html",
            class: r"Twig\Extra\Html\HtmlExtension",
            class_name: "HtmlExtension",
            package: "twig/html-extra",
            filters: &["data_uri", "html_attr_merge", "html_attr_type"],
            functions: &["html_classes", "html_cva", "html_attr"],
            tags: &[],
        },
        CatalogEntry {
            name: "markdown",
            class: r"Twig\Extra\Markdown\MarkdownExtension",
            class_name: "MarkdownExtension",
            package: "twig/markdown-extra",
            filters: &["html_to_markdown", "markdown_to_html"],
            functions: &[],
            tags: &[],
        },
        CatalogEntry {
            name: "intl",
            class: r"Twig\Extra\Intl\IntlExtension",
            class_name: "IntlExtension",
            package: "twig/intl-extra",
            filters: &[
                "country_name",
                "currency_name",
                "currency_symbol",
                "language_name",
                "locale_name",
                "timezone_name",
                "format_currency",
                "format_number",
                "format_decimal_number",
                "format_currency_number",
                "format_percent_number",
                "format_scientific_number",
                "format_spellout_number",
                "format_ordinal_number",
                "format_duration_number",
                "format_date",
                "format_datetime",
                "format_time",
                "format_list",
            ],
            functions: &[
                "country_timezones",
                "language_names",
                "script_names",
                "country_names",
                "locale_names",
                "currency_names",
                "timezone_names",
                "collate",
            ],
            tags: &[],
        },
        CatalogEntry {
            name: "cssinliner",
            class: r"Twig\Extra\CssInliner\CssInlinerExtension",
            class_name: "CssInlinerExtension",
            package: "twig/cssinliner-extra",
            filters: &["inline_css"],
            functions: &[],
            tags: &[],
        },
        CatalogEntry {
            name: "inky",
            class: r"Twig\Extra\Inky\InkyExtension",
            class_name: "InkyExtension",
            package: "twig/inky-extra",
            filters: &["inky_to_html"],
            functions: &[],
            tags: &[],
        },
        CatalogEntry {
            name: "string",
            class: r"Twig\Extra\String\StringExtension",
            class_name: "StringExtension",
            package: "twig/string-extra",
            filters: &["u", "slug", "plural", "singular"],
            functions: &[],
            tags: &[],
        },
    ];

    /// `getClasses()`: `name => class`, in the catalog's order.
    #[must_use]
    pub fn get_classes() -> Vec<(&'static str, &'static str)> {
        Self::EXTENSIONS.iter().map(|e| (e.name, e.class)).collect()
    }

    /// `getFilter($name)`: the class name and package of the first
    /// extension that lists the filter (`[]` in PHP: `None`).
    #[must_use]
    pub fn get_filter(name: &[u8]) -> Option<(&'static str, &'static str)> {
        Self::find(name, |e| e.filters)
    }

    /// `getFunction($name)`, as [`Self::get_filter`].
    #[must_use]
    pub fn get_function(name: &[u8]) -> Option<(&'static str, &'static str)> {
        Self::find(name, |e| e.functions)
    }

    /// `getTag($name)`, as [`Self::get_filter`].
    #[must_use]
    pub fn get_tag(name: &[u8]) -> Option<(&'static str, &'static str)> {
        Self::find(name, |e| e.tags)
    }

    /// `in_array($name, $extension[...], true)` over the catalog.
    fn find(
        name: &[u8],
        names: impl Fn(&CatalogEntry) -> &'static [&'static str],
    ) -> Option<(&'static str, &'static str)> {
        Self::EXTENSIONS
            .iter()
            .find(|e| names(e).iter().any(|n| n.as_bytes() == name))
            .map(|e| (e.class_name, e.package))
    }
}
