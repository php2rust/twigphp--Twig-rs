//! `IntlExtensionTest` of twig/intl-extra v3.32.1: the bounded formatter
//! caches, and the formatter prototypes on the recorded cases
//! (`"prototypes"`: each test's assertions as templates, and edge cases).
//!
//! Upstream: twig/intl-extra Tests/IntlExtensionTest.php

use std::cell::{Ref, RefCell};
use std::rc::Rc;

use php_ext_intl::{Calendar, IntlCalendar, IntlDateFormatter, Number, NumberFormatter};
use php2rs_compatibility_tools::date;
use php2rs_compatibility_tools::intl::Locale;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use serde_json::Value as Json;
use twig::loader::CompiledArrayLoader;
use twig::{Environment, EnvironmentOptions};
use twig_intl_extra::extension::{EXTENSION, MAX_CACHED_FORMATTERS};
use twig_intl_extra::{DateFormatterPrototype, IntlExtension};

use crate::generated::{PROTOTYPES, TEMPLATES};
use crate::{data, environment, error_text, text, without_php_call_site};

/// `testDateFormatterCacheIsBounded`: 250 patterns through
/// `formatDateTime()` (the recorded template); at most 100 formatters
/// are kept, and the last one still formats.
#[test]
fn testDateFormatterCacheIsBounded() {
    let data = data();
    let cases = data["templates"].as_array().unwrap();
    let i = cases
        .iter()
        .position(|c| text(&c["template"]).starts_with("{% for i in 0..249 %}{{ '2019"))
        .unwrap();
    let env = environment(TEMPLATES[i].unwrap());
    let out = env.render(b"index.twig", PhpArray::new()).unwrap();
    assert!(String::from_utf8_lossy(&out).ends_with("2019-08-07-249 "));
    let extension = env.extension(EXTENSION).unwrap();
    let extension = extension
        .as_any()
        .and_then(|a| a.downcast_ref::<IntlExtension>())
        .unwrap();
    assert!(extension.cached_date_formatters() <= MAX_CACHED_FORMATTERS);
    assert_eq!(100, extension.cached_date_formatters());
}

/// `testNumberFormatterCacheIsBounded`: 250 multipliers through
/// `formatNumber()` (the recorded template); at most 100 formatters are
/// kept, more than one.
#[test]
fn testNumberFormatterCacheIsBounded() {
    let data = data();
    let cases = data["templates"].as_array().unwrap();
    let i = cases
        .iter()
        .position(|c| text(&c["template"]).starts_with("{% for i in 0..249 %}{{ 1|format_number"))
        .unwrap();
    let env = environment(TEMPLATES[i].unwrap());
    let out = env.render(b"index.twig", PhpArray::new()).unwrap();
    assert!(String::from_utf8_lossy(&out).ends_with(" 249 250 "));
    let extension = env.extension(EXTENSION).unwrap();
    let extension = extension
        .as_any()
        .and_then(|a| a.downcast_ref::<IntlExtension>())
        .unwrap();
    assert!(extension.cached_number_formatters() <= MAX_CACHED_FORMATTERS);
    assert!(extension.cached_number_formatters() > 1);
}

/// A date prototype whose getters listed in `falses` return `false`, as
/// the tests' anonymous subclasses of `IntlDateFormatter`.
#[derive(Debug)]
struct Overridden {
    formatter: Rc<RefCell<IntlDateFormatter>>,
    falses: Vec<String>,
}

impl Overridden {
    fn is_false(&self, getter: &str) -> bool {
        self.falses.iter().any(|f| f == getter)
    }
}

impl DateFormatterPrototype for Overridden {
    fn formatter(&self) -> Ref<'_, IntlDateFormatter> {
        self.formatter.borrow()
    }

    fn get_date_type(&self) -> Option<i32> {
        (!self.is_false("getDateType")).then(|| self.formatter().get_date_type())
    }

    fn get_time_type(&self) -> Option<i32> {
        (!self.is_false("getTimeType")).then(|| self.formatter().get_time_type())
    }

    fn get_calendar(&self) -> Option<i32> {
        if self.is_false("getCalendar") {
            return None;
        }
        self.formatter().get_calendar()
    }

    fn get_calendar_object(&self) -> Option<IntlCalendar> {
        (!self.is_false("getCalendarObject")).then(|| self.formatter().get_calendar_object())
    }
}

/// `IntlCalendar::createInstance()` and the week setters of a recorded
/// calendar.
fn calendar(spec: &Json) -> Result<IntlCalendar, String> {
    let mut c = IntlCalendar::create_instance(spec["tz"].as_str(), spec["locale"].as_str())
        .map_err(|e| e.to_string())?;
    if let Some(day) = spec["first_day"].as_i64() {
        c.set_first_day_of_week(i32::try_from(day).unwrap())
            .unwrap();
    }
    if let Some(days) = spec["min_days"].as_i64() {
        c.set_minimal_days_in_first_week(i32::try_from(days).unwrap())
            .unwrap();
    }
    Ok(c)
}

/// A recorded calendar: a type or an `IntlCalendar`.
fn calendar_of(spec: &Json) -> Result<Calendar, String> {
    Ok(match spec {
        Json::Object(_) => Calendar::Object(calendar(spec)?),
        other => Calendar::Type(i32::try_from(other.as_i64().unwrap()).unwrap()),
    })
}

fn int(json: &Json) -> i32 {
    i32::try_from(json.as_i64().unwrap()).unwrap()
}

/// The recorded date prototype, or why this port does not make it.
fn date_prototype(spec: &Json) -> Result<Rc<RefCell<IntlDateFormatter>>, String> {
    let locale = spec["locale"].as_str();
    let (date, time) = (int(&spec["date"]), int(&spec["time"]));
    let tz = spec["tz"].as_str();
    let pattern = spec["pattern"].as_str();
    let formatter = match &spec["calendar"] {
        Json::Null => IntlDateFormatter::new(locale, date, time, tz, None, pattern),
        c => match calendar_of(c)? {
            Calendar::Type(t) => IntlDateFormatter::new(locale, date, time, tz, Some(t), pattern),
            Calendar::Object(o) => {
                IntlDateFormatter::new_with_calendar(locale, date, time, tz, o, pattern)
            }
        },
    };
    formatter
        .map(|f| Rc::new(RefCell::new(f)))
        .map_err(|e| e.to_string())
}

/// The recorded number prototype.
fn number_prototype(spec: &Json) -> Result<Rc<RefCell<NumberFormatter>>, String> {
    let locale = spec["locale"].as_str();
    let mut f = match spec["pattern"].as_str() {
        Some(pattern) => NumberFormatter::with_pattern(locale, pattern),
        None => NumberFormatter::new(locale, int(&spec["style"])),
    }
    .map_err(|e| e.to_string())?;
    let pairs = |key: &str| spec[key].as_array().cloned().unwrap_or_default();
    for pair in pairs("attrs") {
        let value = match pair[1].as_i64() {
            Some(i) => Number::Int(i),
            None => Number::Float(pair[1].as_f64().unwrap()),
        };
        f.set_attribute(int(&pair[0]), value).unwrap();
    }
    for pair in pairs("text") {
        assert!(f.set_text_attribute(int(&pair[0]), pair[1].as_str().unwrap()));
    }
    for pair in pairs("symbols") {
        f.set_symbol(int(&pair[0]), pair[1].as_str().unwrap())
            .unwrap();
    }
    Ok(Rc::new(RefCell::new(f)))
}

/// What a step of a case gave: its output, or the error.
type Outcome = Result<String, String>;

/// Runs the recorded case: the prototypes, the extension, each step
/// (`setCalendar()` first when it has one) with what PHP gave. `Err` when
/// this port does not make the case's prototypes.
fn run(case: &Json, first: usize) -> Result<Vec<(Outcome, Outcome)>, String> {
    let date = match &case["date"] {
        Json::Null => None,
        spec => Some(date_prototype(spec)?),
    };
    let falses: Vec<String> = case["date"]["false"].as_array().map_or_else(Vec::new, |a| {
        a.iter().map(|f| f.as_str().unwrap().to_owned()).collect()
    });
    let prototype: Option<Rc<dyn DateFormatterPrototype>> = date.clone().map(|d| {
        if falses.is_empty() {
            d as Rc<dyn DateFormatterPrototype>
        } else {
            Rc::new(Overridden {
                formatter: d,
                falses: falses.clone(),
            })
        }
    });
    let number = match &case["number"] {
        Json::Null => None,
        spec => Some(number_prototype(spec)?),
    };
    // As the recording: UTC, and LANG=en_US.UTF-8's locale.
    date::date_default_timezone_set("UTC");
    Locale::set_default("en_US");
    let options = EnvironmentOptions {
        strict_variables: true,
        ..EnvironmentOptions::default()
    };
    let extension = IntlExtension::with_prototypes(prototype, number);
    let env = Environment::with_options(vec![Rc::new(extension)], options).unwrap();
    env.add_global("global", Value::from("global")).unwrap();
    if let Some(zone) = case["core_timezone"].as_str() {
        env.core_options_mut().timezone = Some(zone.to_owned());
    }
    let mut outcomes = Vec::new();
    let cached = |of: fn(&IntlExtension) -> usize| {
        let extension = env.extension(EXTENSION).unwrap();
        extension
            .as_any()
            .and_then(|a| a.downcast_ref::<IntlExtension>())
            .map_or(0, of)
    };
    for (i, step) in case["steps"].as_array().unwrap().iter().enumerate() {
        if let Some(spec) = step.get("set_calendar") {
            let date = date.as_ref().unwrap();
            let set = calendar_of(spec)?;
            let result = date
                .borrow_mut()
                .set_calendar(set)
                .map_err(|e| e.to_string())?;
            assert_eq!(step["set_calendar_result"].as_bool().unwrap(), result);
        }
        if let Some(locale) = step["set_locale"].as_str() {
            Locale::set_default(locale);
        }
        let templates = PROTOTYPES[first + i].unwrap();
        env.set_loader(Rc::new(CompiledArrayLoader { templates }));
        let got = env
            .render(b"index.twig", PhpArray::new())
            .map(|out| String::from_utf8_lossy(&out).into_owned())
            .map_err(|e| error_text(&e));
        let want = match step.get("output") {
            Some(out) => Ok(text(out)),
            None => Err(without_php_call_site(&text(&step["error"]))),
        };
        outcomes.push((got, want));
    }
    match case["test"].as_str() {
        Some("testNumberFormatterCacheSkipsLongSymbols") => {
            assert_eq!(0, cached(IntlExtension::cached_number_formatters));
        }
        Some("testDateFormatterCacheSkipsLongPatterns") => {
            assert_eq!(1, cached(IntlExtension::cached_date_formatters));
        }
        Some("testCollatorCacheIsBounded") => {
            assert_eq!(
                MAX_CACHED_FORMATTERS,
                cached(IntlExtension::cached_collators)
            );
        }
        _ => {}
    }
    Ok(outcomes)
}

/// Each recorded case with the index of its first step in `PROTOTYPES`.
fn cases() -> Vec<(usize, Json)> {
    let data = data();
    let mut first = 0;
    let mut out = Vec::new();
    for case in data["prototypes"].as_array().unwrap() {
        out.push((first, case.clone()));
        first += case["steps"].as_array().unwrap().len();
    }
    out
}

/// Whether an outcome is this port's refusal (docs/differences.md;
/// php-date's for a time zone abbreviation).
fn refused(outcome: &Outcome) -> bool {
    matches!(outcome, Err(e) if e.contains("docs/differences.md") || e.contains("not supported by this port"))
}

/// Runs the cases of a test (`None`: the edge cases) and checks each
/// step gives what PHP gave; `refusals` is the number of steps (or
/// prototypes) this port refuses, which must be refused with the README's
/// docs/differences.md.
fn check(test: Option<&str>, refusals: usize) {
    let mut seen = 0;
    let mut refused_here = 0;
    for (first, case) in cases() {
        if case["test"].as_str() != test {
            continue;
        }
        seen += 1;
        match run(&case, first) {
            Ok(outcomes) => {
                for (got, want) in outcomes {
                    if got != want && refused(&got) {
                        eprintln!("refused: {got:?}, PHP: {want:?}");
                        refused_here += 1;
                    } else {
                        assert_eq!(want, got, "{case}");
                    }
                }
            }
            Err(e) => {
                assert!(e.contains("Not supported by this port"), "{e}");
                eprintln!("refused prototype: {e}");
                refused_here += 1;
            }
        }
    }
    assert!(seen > 0);
    assert_eq!(refusals, refused_here, "refusals of {test:?}");
}

/// `testFormatterWithoutProto`.
#[test]
fn testFormatterWithoutProto() {
    check(Some("testFormatterWithoutProto"), 0);
}

/// `testFormatterWithoutProtoFallsBackToCoreExtensionTimezone`.
#[test]
fn testFormatterWithoutProtoFallsBackToCoreExtensionTimezone() {
    check(
        Some("testFormatterWithoutProtoFallsBackToCoreExtensionTimezone"),
        0,
    );
}

/// `testFormatterWithoutProtoSkipTimezoneConverter`.
#[test]
fn testFormatterWithoutProtoSkipTimezoneConverter() {
    check(Some("testFormatterWithoutProtoSkipTimezoneConverter"), 0);
}

/// `testFormatterProto`.
#[test]
fn testFormatterProto() {
    check(Some("testFormatterProto"), 0);
}

/// `testFormatterOverridenProto`.
#[test]
fn testFormatterOverridenProto() {
    check(Some("testFormatterOverridenProto"), 1);
}

/// `testFormatterProtoDoesNotOverrideExplicitFormats`.
#[test]
fn testFormatterProtoDoesNotOverrideExplicitFormats() {
    check(Some("testFormatterProtoDoesNotOverrideExplicitFormats"), 0);
}

/// `testFormatterCalendarPrecedence`.
#[test]
fn testFormatterCalendarPrecedence() {
    check(Some("testFormatterCalendarPrecedence"), 4);
}

/// `testFormatterObjectCalendarChangesAreApplied`.
#[test]
fn testFormatterObjectCalendarChangesAreApplied() {
    check(Some("testFormatterObjectCalendarChangesAreApplied"), 0);
}

/// `testFormatterProtoFormatFailuresFallBackToMedium`.
#[test]
fn testFormatterProtoFormatFailuresFallBackToMedium() {
    check(Some("testFormatterProtoFormatFailuresFallBackToMedium"), 0);
}

/// `testFormatterProtoWithCustomPatternIsUsedByDefault`.
#[test]
fn testFormatterProtoWithCustomPatternIsUsedByDefault() {
    check(
        Some("testFormatterProtoWithCustomPatternIsUsedByDefault"),
        0,
    );
}

/// `testFormatterProtoPatternDoesNotOverrideAnExplicitLocale`.
#[test]
fn testFormatterProtoPatternDoesNotOverrideAnExplicitLocale() {
    check(
        Some("testFormatterProtoPatternDoesNotOverrideAnExplicitLocale"),
        1,
    );
}

/// `testFormatterProtoWithoutDateAndTimeStylesKeepsItsLocale`.
#[test]
fn testFormatterProtoWithoutDateAndTimeStylesKeepsItsLocale() {
    check(
        Some("testFormatterProtoWithoutDateAndTimeStylesKeepsItsLocale"),
        0,
    );
}

/// The edge cases of the recording: prototypes of other locales, styles,
/// calendars and patterns.
#[test]
fn prototypeEdgeCases() {
    check(None, 3);
}

/// `testCollateComparesNullAsAnEmptyString`.
#[test]
fn testCollateComparesNullAsAnEmptyString() {
    check(Some("testCollateComparesNullAsAnEmptyString"), 0);
}

/// `testCollateDependsOnTheLocale`.
#[test]
fn testCollateDependsOnTheLocale() {
    check(Some("testCollateDependsOnTheLocale"), 0);
}

/// `testCollateThrowsOnInvalidUtf8`.
#[test]
fn testCollateThrowsOnInvalidUtf8() {
    check(Some("testCollateThrowsOnInvalidUtf8"), 0);
}

/// `testCollateUsesTheDefaultLocale`.
#[test]
fn testCollateUsesTheDefaultLocale() {
    check(Some("testCollateUsesTheDefaultLocale"), 0);
}

/// `testCollatorCacheIsBounded`.
#[test]
fn testCollatorCacheIsBounded() {
    check(Some("testCollatorCacheIsBounded"), 0);
}

/// `testDateFormatterCacheSkipsLongPatterns`.
#[test]
fn testDateFormatterCacheSkipsLongPatterns() {
    check(Some("testDateFormatterCacheSkipsLongPatterns"), 0);
}

/// `testFormatterWithTimezoneAbbreviation`.
#[test]
fn testFormatterWithTimezoneAbbreviation() {
    check(Some("testFormatterWithTimezoneAbbreviation"), 0);
}

/// `testFormatterWithTimezoneAbbreviationAsDefaultTimezone`.
#[test]
fn testFormatterWithTimezoneAbbreviationAsDefaultTimezone() {
    check(
        Some("testFormatterWithTimezoneAbbreviationAsDefaultTimezone"),
        0,
    );
}

/// `testFormatterWithTimezoneAbbreviationKeepsTheIcuNameWhenTheOffsetMatches`.
#[test]
fn testFormatterWithTimezoneAbbreviationKeepsTheIcuNameWhenTheOffsetMatches() {
    check(
        Some("testFormatterWithTimezoneAbbreviationKeepsTheIcuNameWhenTheOffsetMatches"),
        0,
    );
}

/// `testNumberAttributesOverrideTheFormatterProto`.
#[test]
fn testNumberAttributesOverrideTheFormatterProto() {
    check(Some("testNumberAttributesOverrideTheFormatterProto"), 0);
}

/// `testNumberFormatterCacheSkipsLongSymbols`.
#[test]
fn testNumberFormatterCacheSkipsLongSymbols() {
    check(Some("testNumberFormatterCacheSkipsLongSymbols"), 0);
}

/// `testNumberFormatterProtoAffixesOnlyApplyToItsStyle`.
#[test]
fn testNumberFormatterProtoAffixesOnlyApplyToItsStyle() {
    check(
        Some("testNumberFormatterProtoAffixesOnlyApplyToItsStyle"),
        0,
    );
}

/// `testNumberFormatterProtoCurrencyCodeIsNotUsedForOtherCurrencies`.
#[test]
fn testNumberFormatterProtoCurrencyCodeIsNotUsedForOtherCurrencies() {
    check(
        Some("testNumberFormatterProtoCurrencyCodeIsNotUsedForOtherCurrencies"),
        0,
    );
}

/// `testNumberFormatterProtoCurrencyWithoutSymbol`.
#[test]
fn testNumberFormatterProtoCurrencyWithoutSymbol() {
    check(Some("testNumberFormatterProtoCurrencyWithoutSymbol"), 0);
}

/// `testNumberFormatterProtoDecimalWithMultiplier`.
#[test]
fn testNumberFormatterProtoDecimalWithMultiplier() {
    check(Some("testNumberFormatterProtoDecimalWithMultiplier"), 0);
}

/// `testNumberFormatterProtoLocaleIsUsedWhenNoLocaleIsGiven`.
#[test]
fn testNumberFormatterProtoLocaleIsUsedWhenNoLocaleIsGiven() {
    check(
        Some("testNumberFormatterProtoLocaleIsUsedWhenNoLocaleIsGiven"),
        1,
    );
}

/// `testNumberFormatterProtoMinimumDigitsKeepTheMaximum`.
#[test]
fn testNumberFormatterProtoMinimumDigitsKeepTheMaximum() {
    check(
        Some("testNumberFormatterProtoMinimumDigitsKeepTheMaximum"),
        0,
    );
}

/// `testNumberFormatterProtoSettingsAreUsedForAllStylesAndLocales`.
#[test]
fn testNumberFormatterProtoSettingsAreUsedForAllStylesAndLocales() {
    check(
        Some("testNumberFormatterProtoSettingsAreUsedForAllStylesAndLocales"),
        0,
    );
}

/// `testNumberFormatterProtoStyleAndLocaleAreNotInherited`.
#[test]
fn testNumberFormatterProtoStyleAndLocaleAreNotInherited() {
    check(
        Some("testNumberFormatterProtoStyleAndLocaleAreNotInherited"),
        0,
    );
}

/// `testNumberFormatterProtoWithPattern`.
#[test]
fn testNumberFormatterProtoWithPattern() {
    check(Some("testNumberFormatterProtoWithPattern"), 0);
}

/// `testNumberFormatterProtoWithPatternDoesNotDependOnTheDefaultLocaleOfThePreviousCalls`.
#[test]
fn testNumberFormatterProtoWithPatternDoesNotDependOnTheDefaultLocaleOfThePreviousCalls() {
    check(
        Some(
            "testNumberFormatterProtoWithPatternDoesNotDependOnTheDefaultLocaleOfThePreviousCalls",
        ),
        0,
    );
}

/// `testNumberFormatterProtoWithPercentPattern`.
#[test]
fn testNumberFormatterProtoWithPercentPattern() {
    check(Some("testNumberFormatterProtoWithPercentPattern"), 0);
}

/// `testNumberFormatterProtoWithRuleBasedStyle`.
#[test]
fn testNumberFormatterProtoWithRuleBasedStyle() {
    check(Some("testNumberFormatterProtoWithRuleBasedStyle"), 1);
}
