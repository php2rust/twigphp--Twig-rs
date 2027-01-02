//! PHP's `IntlDateFormatter`, `NumberFormatter` and `IntlCalendar` in Rust, on
//! ICU4X 2.3. The results are those of PHP 8.4 with ICU 78.3 (CLDR 48).
//!
//! ```
//! use php2rs_ext_intl::{IntlDateFormatter, Number, NumberFormatter};
//!
//! let numbers = NumberFormatter::new(Some("de"), NumberFormatter::DECIMAL)?;
//! let text = numbers.format(Number::Float(1234.5), NumberFormatter::TYPE_DEFAULT)?;
//! assert_eq!(text.as_deref(), Some("1.234,5"));
//!
//! let prices = NumberFormatter::new(Some("en_US"), NumberFormatter::CURRENCY)?;
//! assert_eq!(prices.format_currency(9.99, "EUR")?.as_deref(), Some("€9.99"));
//!
//! let dates = IntlDateFormatter::new(
//!     Some("fr"),
//!     IntlDateFormatter::LONG,
//!     IntlDateFormatter::NONE,
//!     Some("UTC"),
//!     None,
//!     None,
//! )?;
//! assert_eq!(dates.format_timestamp(0.0)?, "1 janvier 1970");
//! # Ok::<(), php2rs_ext_intl::Error>(())
//! ```
//!
//! What is checked against PHP, and [what is different][differences], is in the
//! README.
//!
//! [differences]: https://github.com/php2rust/twigphp--Twig-rs/blob/main/ext/intl/README.md
//!
//! The style patterns (`IntlDateFormatter::FULL` ... `SHORT`) are ICU's,
//! recorded per locale (`data/date_patterns.tsv`); the fields of a pattern
//! are formatted with ICU4X's names (months, weekdays, eras, AM/PM, time
//! zones) and digits, and with ICU's names ICU4X has none for (flexible
//! day periods, quarters: `data/date_names.tsv`).
//!
//! `NumberFormatter` formats with ICU's patterns, symbols and currency
//! data, recorded per locale (`data/number_*.tsv`), on exact decimals
//! (`fixed_decimal`).
//!
//! Upstream: none (PHP's ext/intl)

mod calendar;
mod date_formatter;
mod date_pattern;
mod date_patterns;
mod error;
mod number_data;
mod number_formatter;
mod number_pattern;
mod week;

pub use calendar::{ACTUAL_LOCALE, IntlCalendar, VALID_LOCALE};
pub use date_formatter::{Calendar, IntlDateFormatter, zone_offset};
pub use error::Error;
pub use number_formatter::{Number, NumberFormatter};
