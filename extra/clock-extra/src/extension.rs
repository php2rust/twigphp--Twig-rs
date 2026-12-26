//! Port of `ClockExtension`: the current time of a PSR-20 clock.
//!
//! The dates are in the time zone of the core extension, as those of the
//! `date()` function are. Give it to the environment, or
//! [`callables::attribute_extension`] together with a runtime loader to
//! make it only when a template calls one of its functions.
//!
//! Upstream: twig/clock-extra ClockExtension.php

use std::any::Any;
use std::rc::Rc;

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use symfony_clock::PsrClockInterface;
use twig::extension::Extension;
use twig::extension::attribute::AttributeExtension;
use twig::runtime::core;
use twig::{Environment, Error, TwigCallable};

use crate::{NativeClock, callables};

/// `ClockExtension`.
pub struct ClockExtension {
    clock: Rc<dyn PsrClockInterface>,
    attributes: AttributeExtension,
}

impl Default for ClockExtension {
    /// `new ClockExtension()`: the system time.
    fn default() -> Self {
        Self::new(None)
    }
}

impl ClockExtension {
    /// `new ClockExtension($clock)`: the system time without a clock.
    #[must_use]
    pub fn new(clock: Option<Rc<dyn PsrClockInterface>>) -> Self {
        Self {
            clock: clock.unwrap_or_else(|| Rc::new(NativeClock)),
            attributes: callables::attribute_extension(),
        }
    }

    /// `now($env)`: the current time of the clock.
    ///
    /// # Errors
    ///
    /// The time zone's error when the environment's is invalid.
    pub fn now(&self, env: &Environment) -> Result<DateTimeImmutable, Error> {
        Ok(self.clock.now().set_timezone(&core::get_timezone(env)?))
    }

    /// `today($env)`: the start of the current day of the clock.
    ///
    /// # Errors
    ///
    /// As [`Self::now`].
    pub fn today(&self, env: &Environment) -> Result<DateTimeImmutable, Error> {
        const DAY: i64 = 86400;
        let now = self.now(env)?;
        let zone = now.get_timezone();
        let local = now.get_timestamp() + i64::from(now.get_offset());
        let midnight = local - local.rem_euclid(DAY);
        let next_midnight = midnight + DAY;

        // IANA offsets are less than a day, so the first instant must fall
        // within this window. The zones whose transitions are refused have
        // none at midnight: setTime() gives their start of the day.
        let transitions = zone
            .get_transitions(midnight - DAY, next_midnight)
            .ok()
            .flatten()
            .unwrap_or_default();
        for (i, transition) in transitions.iter().enumerate() {
            let offset = i64::from(transition.offset);
            let start = transition.ts.max(midnight - offset);
            let end = transitions
                .get(i + 1)
                .map_or(next_midnight, |next| next.ts)
                .min(next_midnight - offset);

            if start < end {
                let utc = DateTimeZone::new("UTC").map_err(|e| core::date_error(&e))?;
                return Ok(now
                    .set_timezone(&utc)
                    .set_timestamp(start)
                    .set_timezone(&zone));
            }
        }

        now.set_time(0, 0, 0, 0).map_err(|e| core::date_error(&e))
    }
}

impl Extension for ClockExtension {
    fn name(&self) -> &str {
        self.attributes.name()
    }

    fn check(&self) -> Result<(), Error> {
        self.attributes.check()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        self.attributes.functions()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}
