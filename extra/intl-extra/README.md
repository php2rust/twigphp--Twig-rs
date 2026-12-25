# php2rust-twig-intl-extra

A port of `twig/intl-extra` v3.32.0 (`a89c97f8`) for the
[php2rust-twig](../..) compiler and runtime (library name
`twig_intl_extra`). twig/intl-extra is copyright (c) Fabien Potencier, MIT
([LICENSE](LICENSE)). Unofficial, not affiliated with or endorsed by Twig
or Symfony.

**Status.** The date filters (`format_datetime`, `format_date`,
`format_time`), the number filters (`format_number`, `format_*_number`,
`format_currency`), the name filters and functions (`country_name`,
`country_names`, ...), `collate` and the formatter prototypes are ported.

```rust
// new IntlExtension($dateFormatterPrototype, $numberFormatterPrototype)
let date = Rc::new(RefCell::new(IntlDateFormatter::new(Some("fr"), IntlDateFormatter::FULL, IntlDateFormatter::FULL, Some("Europe/Paris"), None, None)?));
let number = Rc::new(RefCell::new(NumberFormatter::new(Some("fr"), NumberFormatter::DECIMAL)?));
let extension = IntlExtension::with_prototypes(Some(date), Some(number));
```

The prototypes are shared (`Rc<RefCell<_>>`): a change made to one later,
as `setCalendar()`, applies to the next call, as in PHP. What PHP code
does with a subclass of `IntlDateFormatter` that overrides its getters,
a type implementing `DateFormatterPrototype` does.

## Backends

| PHP library | Rust | Why |
|---|---|---|
| ext/intl `IntlDateFormatter` and `NumberFormatter` (ICU) | `php2rust-ext-intl` ([`ext/intl`](../../ext/intl)), on ICU4X 2.3 | ICU4X ships CLDR 48, the CLDR of ICU 78.3; ICU's own patterns and the names ICU4X lacks are recorded from PHP on ICU 78.3 (its README) |
| `Locale::getDefault()` | php2rust-intl (php2rust/compatibility-tools) | shared with symfony-rs |
| `CoreExtension::convertDate()` | php2rust-twig's core runtime (php2rust-date) | the same conversion the `date` filter uses |
| symfony/intl `Countries`, `Currencies`, `Languages`, `Locales`, `Scripts`, `Timezones` | `symfony-intl` ([php2rust/symfony--symfony-rs](https://github.com/php2rust/symfony--symfony-rs)) | symfony/intl's own data, as upstream uses it |

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `IntlExtension`: every filter and function of `getFilters()` and `getFunctions()`, with upstream's parameters (named arguments, defaults) | `IntlExtension.php` | the fixtures compile and render through them |
| `format_datetime`, `format_date`, `format_time`: `convertDate()` of the date with `$timezone` (null: the core extension's zone; false: the date's own), the formatter in the date's zone (an offset zone as `GMT+hh:mm`), the date and time types (`medium` by default, `none` for the other half in `format_date` and `format_time`), `$pattern`, `$calendar` (`gregorian`, else the locale's), `$locale` (`Locale::getDefault()` by default), the unknown-format `RuntimeError`s with upstream's texts, the exceptions `IntlDateFormatter` throws, the `?string`/`string` parameter types | `formatDateTime()`, `formatDate()`, `formatTime()`, `createDateFormatter()` | `format_date_ICU72.test`; 55 edge-case templates recorded from PHP 8.4 on ICU 78.3 (`tests/data/intl_extra.json`, `oracle/recorders/twig_intl_extra.php`, `scripts/record.sh twig-intl-extra`): 52 equal, 2 refused, 1 known difference (below) |
| `format_number`, `format_*_number`, `format_currency`: the types (`default`, `int32`, `int64`, `double`) and styles, the attributes by name (`rounding_mode` and `padding_position` by their names), sorted, set on the cached formatter on every call, `$locale` (`Locale::getDefault()` by default), the unknown type, style, attribute, mode and position `RuntimeError`s and "Unable to format the given number (as a currency)." with upstream's texts, PHP's `int\|float` and `float` coercion of the number and the attribute values (numeric strings, `bool`, `null`; a `TypeError` otherwise), the exceptions `NumberFormatter` throws | `formatCurrency()`, `formatNumber()`, `formatNumberStyle()`, `createNumberFormatter()` | `format_currency.test`; 32 edge-case templates (the same recording): 30 equal, 2 refused (below) |
| The prototypes of `new IntlExtension($dateFormatterPrototype, $numberFormatterPrototype)` (`IntlExtension::with_prototypes()`): for a date, the prototype's locale when none is given (`getLocale()`, or for `root` its calendar's valid locale), its date and time types when not given (`false`: `medium`), its calendar type or calendar object when not given (a calendar object makes a new formatter, not cached, so changes to it apply), its pattern when neither a pattern nor a type is given and it is not the one ICU derives (`derivedPrototypePattern()`, cached per pattern); for a number, every attribute `$attrs` does not set (`false` as 0, the rounding mode and padding position by name), the 8 text attributes and 18 symbols, all in the cache key | `IntlExtension.php` | the 12 prototype tests of `IntlExtensionTest`, from 20 recorded cases (32 renders: 25 equal, 7 refused, below), and 14 edge-case prototypes (37 renders: 34 equal, 3 refused) recorded from PHP 8.4 on ICU 78.3 (`tests/data/intl_extra.json`, `"prototypes"`) |
| The date and number formatter caches: at most 100 each (`MAX_CACHED_FORMATTERS`), the oldest dropped first, one with a key over 4096 bytes not kept, keyed as upstream (the number key with the attributes' `json_encode()`) | `createDateFormatter()`, `createNumberFormatter()` | `testDateFormatterCacheIsBounded`, `testNumberFormatterCacheIsBounded`, `testDateFormatterCacheSkipsLongPatterns`, `testNumberFormatterCacheSkipsLongSymbols` |
| `format_list` throws upstream's `RuntimeError` (PHP 8.4 has no `IntlListFormatter`) | `formatList()` | `format_list.test` |
| `collate`: two strings compared in the order of `$locale` (`Locale::getDefault()` by default), `null` as `''`; one collator for each locale, at most 100; the `RuntimeError` for text that is not UTF-8 | `collate()` | `collate.test`, the five `testCollat*` tests |
| A zone that is an abbreviation (`EDT`, `Z`, `PST`): its name when ICU has the same offset for it at that date, else the date's offset | `toIcuTimezone()` | the three `testFormatterWithTimezoneAbbreviation*` tests, 15 more zones recorded from PHP |
| A number prototype's own settings (those that differ from a formatter of its locale and style) for every style and locale, its affixes for its style only, its locale when none is given; a prototype with a pattern | `prototypeNumberSettings()`, `createNumberFormatter()` | the `testNumberFormatterProto*` tests |
| `country_name`, `currency_name`, `currency_symbol`, `language_name`, `locale_name`, `timezone_name`: `''` for `null`, the name in `$locale` (`Locale::getDefault()` by default), the code itself when symfony/intl has no name; `country_timezones`, `language_names`, `script_names`, `country_names`, `locale_names`, `currency_names`, `timezone_names`: symfony/intl's lists, `[]` when it has none; the `?string`/`string` parameter types | `getCountryName()` ... `getTimezoneNames()` | the 12 name fixtures (`country_name.test` ...); 12 edge-case templates (the same recording): 11 equal, 1 refused (below) |

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| The `*_names` functions with `en_US_POSIX` | the names in ICU's POSIX order | a `RuntimeError` saying so | php-intl's `Collator` does not provide the POSIX collation ([symfony-intl's README](https://github.com/php2rust/symfony--symfony-rs/blob/main/src/Symfony/Component/Intl/README.md)); 1 template is refused |
| The `scientific`, `spellout`, `ordinal` and `duration` styles (`format_scientific_number`, `format_spellout_number`, ...) | ICU's scientific notation and rule-based formats | a `RuntimeError` saying so | ext/intl's `NumberFormatter` writes the decimal, percent and currency styles only ([its README](../../ext/intl/README.md)); `format_number.test` (a spellout line), 2 templates, the spellout call of `testFormatterOverridenProto` and 1 edge-case prototype render are refused |
| The `relative_*` date formats | ICU's "today", "yesterday" | refused (`RuntimeError`) | ext/intl does not have ICU's relative day names yet; `format_date_php8_ICU72.test` is refused |
| What ext/intl refuses (some low-data locales, generic zone names `v`, non-Gregorian `traditional` calendars, dates before 1582) | formatted | a `RuntimeError` saying so | [ext/intl's README](../../ext/intl/README.md) |
| Non-Gregorian calendars from a prototype: a `TRADITIONAL` prototype of a locale whose calendar is not the Gregorian one (`th_TH`, `ja_JP@calendar=japanese`), an `IntlCalendar` of another calendar (`en_US@calendar=hebrew`), the `@calendar=gregorian` pattern `derivedPrototypePattern()` asks for such a locale | formatted | the prototype is refused (`Error::Unsupported` from ext/intl), or a `RuntimeError` saying so | as the row above; in `testFormatterCalendarPrecedence` 3 prototypes and the `traditional` call on `th_TH`, in `testFormatterProtoPatternDoesNotOverrideAnExplicitLocale` the `ja_JP` prototype, and 2 edge-case renders are refused |
| `GMT+03:00` as `$timezone` | a `DateTimeZone` | php2rust-date's "Unknown or bad timezone" | php2rust-date does not parse `GMT+hh:mm` names; one recorded template differs |
| `TypeError` texts | name the PHP file and line of the call | without them | compiled templates have no PHP call site |
