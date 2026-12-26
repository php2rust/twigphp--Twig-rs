//! Tests/ClockExtensionTest.php at twig/clock-extra
//! bb46d0ab64390d248f26f066f2671c944a13a30c. Names and assertions are
//! PHPUnit's; the templates are compiled by build.rs.
//!
//! Upstream: twig/clock-extra Tests/ClockExtensionTest.php

use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use rstest::rstest;
use symfony_clock::PsrClockInterface;
use twig::extension::Extension;
use twig::loader::CompiledArrayLoader;
use twig::runtime_loader::{FactoryRuntimeLoader, Runtime};
use twig::{Environment, EnvironmentOptions};
use twig_clock_extra::{ClockExtension, callables};

use crate::generated::TEMPLATES;

/// `FrozenClock`; its time is shared by its clones.
#[derive(Debug, Clone)]
#[expect(
    clippy::disallowed_types,
    reason = "a PSR-20 clock is Send and Sync in symfony-clock"
)]
struct FrozenClock(Arc<Mutex<DateTimeImmutable>>);

impl FrozenClock {
    #[expect(
        clippy::disallowed_types,
        reason = "a PSR-20 clock is Send and Sync in symfony-clock"
    )]
    fn new(time: &str) -> Self {
        Self(Arc::new(Mutex::new(date(time))))
    }

    fn modify(&self, modifier: &str) {
        let mut now = self.0.lock().unwrap();
        *now = now.modify(modifier).unwrap();
    }
}

impl PsrClockInterface for FrozenClock {
    fn now(&self) -> DateTimeImmutable {
        self.0.lock().unwrap().clone()
    }
}

fn date(text: &str) -> DateTimeImmutable {
    DateTimeImmutable::new(text, None).unwrap()
}

fn set_timezone(twig: &Environment, timezone: &str) {
    twig.core_options_mut().timezone = Some(timezone.to_owned());
}

fn environment(extension: Rc<dyn Extension>, timezone: Option<&str>) -> Environment {
    let twig = Environment::with_options(vec![extension], EnvironmentOptions::default()).unwrap();
    twig.set_loader(Rc::new(CompiledArrayLoader {
        templates: TEMPLATES,
    }));
    if let Some(timezone) = timezone {
        set_timezone(&twig, timezone);
    }
    twig
}

/// `createEnvironment($clock, $timezone)`, and its extension.
fn create_environment(clock: FrozenClock, timezone: &str) -> (Environment, Rc<ClockExtension>) {
    let extension = Rc::new(ClockExtension::new(Some(Rc::new(clock))));
    let twig = environment(Rc::clone(&extension) as Rc<_>, Some(timezone));
    (twig, extension)
}

fn render(twig: &Environment, name: &str) -> String {
    String::from_utf8(twig.render(name.as_bytes(), PhpArray::new()).unwrap()).unwrap()
}

#[test]
fn testNowReturnsTheTimeOfTheClock() {
    let clock = FrozenClock::new("2026-03-14 10:15:30.123456 UTC");
    let (twig, extension) = create_environment(clock.clone(), "UTC");

    assert_eq!(
        "2026-03-14T10:15:30.123456+00:00",
        extension.now(&twig).unwrap().format("Y-m-d\\TH:i:s.uP")
    );
    assert_eq!("2026-03-14 10:15:30", render(&twig, "now"));

    clock.modify("+90 seconds");

    assert_eq!("2026-03-14 10:17:00", render(&twig, "now"));
}

#[test]
fn testTodayReturnsMidnightOfTheClock() {
    let clock = FrozenClock::new("2026-03-14 10:15:30.123456 UTC");
    let (twig, extension) = create_environment(clock, "UTC");

    assert_eq!(
        "2026-03-14T00:00:00.000000+00:00",
        extension.today(&twig).unwrap().format("Y-m-d\\TH:i:s.uP")
    );
    assert_eq!("2026-03-14 00:00:00", render(&twig, "today"));
}

#[rstest]
#[case::first_midnight("2024-11-03 04:45 UTC", "2024-11-03T00:00:00-04:00", "America/Havana")]
#[case::second_midnight("2024-11-03 05:45 UTC", "2024-11-03T00:00:00-04:00", "America/Havana")]
#[case::noon_after_a_repeated_midnight(
    "2024-11-03 17:00 UTC",
    "2024-11-03T00:00:00-04:00",
    "America/Havana"
)]
#[case::skipped_midnight("2024-03-10 17:00 UTC", "2024-03-10T01:00:00-04:00", "America/Havana")]
#[case::repeated_midnight_outside_of_dst(
    "2010-03-04 14:00 UTC",
    "2010-03-05T00:00:00+11:00",
    "Antarctica/Casey"
)]
fn testTodayReturnsTheStartOfTheLocalDay(
    #[case] time: &str,
    #[case] expected: &str,
    #[case] timezone: &str,
) {
    let (twig, _) = create_environment(FrozenClock::new(time), timezone);

    assert_eq!(expected, render(&twig, "today_iso"));
}

#[test]
fn testTodaySupportsFixedOffsetTimezones() {
    let (twig, _) = create_environment(FrozenClock::new("2026-03-14 23:30 UTC"), "+05:30");

    assert_eq!("2026-03-15T00:00:00+05:30", render(&twig, "today_iso"));
}

/// The zones whose transitions `getTransitions()` does not give here.
#[test]
fn today_in_a_zone_with_negative_dst() {
    let (twig, _) = create_environment(FrozenClock::new("2026-07-14 23:30 UTC"), "Europe/Dublin");

    assert_eq!("2026-07-15T00:00:00+01:00", render(&twig, "today_iso"));
}

#[test]
fn testDatesAreReturnedInTheTimezoneOfTwig() {
    // the 14th for the clock, already the 15th where the templates are rendered
    let clock = FrozenClock::new("2026-03-14 23:30:00 UTC");
    let (twig, extension) = create_environment(clock, "Europe/Paris");

    assert_eq!(
        "2026-03-15T00:30:00+01:00",
        extension.now(&twig).unwrap().format("c")
    );
    assert_eq!(
        "2026-03-15T00:00:00+01:00",
        extension.today(&twig).unwrap().format("c")
    );
    assert_eq!("2026-03-15 00:00", render(&twig, "today_minutes"));
}

#[test]
fn testDatesFollowTheTimezoneOfTwigWhenItChanges() {
    let clock = FrozenClock::new("2026-03-14 23:30:00 UTC");
    let (twig, extension) = create_environment(clock, "UTC");

    assert_eq!(
        "2026-03-14T00:00:00+00:00",
        extension.today(&twig).unwrap().format("c")
    );

    set_timezone(&twig, "Asia/Tokyo");

    assert_eq!(
        "2026-03-15T00:00:00+09:00",
        extension.today(&twig).unwrap().format("c")
    );
}

#[test]
fn testDatesCompareInTemplates() {
    let (twig, _) = create_environment(FrozenClock::new("2026-03-14 10:15:30 UTC"), "UTC");
    let render = |due: &str| {
        let mut context = PhpArray::new();
        context.insert("due", Value::new_object(date(due)));
        twig.render(b"compare", context).unwrap()
    };

    assert_eq!(b"overdue".to_vec(), render("2026-03-13 23:59:59 UTC"));
    assert_eq!(b"due today".to_vec(), render("2026-03-14 00:00:00 UTC"));
    assert_eq!(b"open".to_vec(), render("2026-03-14 10:15:31 UTC"));
}

#[test]
fn testExtensionCanBeLoadedAsARuntime() {
    let created = Rc::new(Cell::new(false));
    let twig = environment(Rc::new(callables::attribute_extension()), Some("UTC"));
    let flag = Rc::clone(&created);
    twig.add_runtime_loader(Rc::new(FactoryRuntimeLoader::default().with(
        callables::CLASS,
        move || {
            flag.set(true);
            let clock = FrozenClock::new("2026-03-14 10:15:30 UTC");
            Ok(Rc::new(ClockExtension::new(Some(Rc::new(clock)))) as Runtime)
        },
    )));

    assert_eq!("static", render(&twig, "static"));
    assert!(!created.get());

    assert_eq!("2026-03-14 00:00", render(&twig, "today_minutes"));
    assert!(created.get());
}

#[test]
fn testSystemTimeIsUsedWithoutAClock() {
    let extension = Rc::new(ClockExtension::default());
    let twig = environment(Rc::clone(&extension) as Rc<_>, None);

    let micros = |date: &DateTimeImmutable| date.format("U.u");
    let before = DateTimeImmutable::now();
    let now = extension.now(&twig).unwrap();

    assert!(micros(&before) <= micros(&now));
    assert!(micros(&now) <= micros(&DateTimeImmutable::now()));
}
