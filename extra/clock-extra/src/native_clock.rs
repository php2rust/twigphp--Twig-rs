//! Port of `NativeClock`: the system time, the clock of a
//! `ClockExtension` made without one.
//!
//! Upstream: twig/clock-extra NativeClock.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use symfony_clock::PsrClockInterface;

/// `NativeClock`.
#[derive(Debug, Clone, Copy, Default)]
pub struct NativeClock;

impl PsrClockInterface for NativeClock {
    /// `now()`: `new \DateTimeImmutable()`.
    fn now(&self) -> DateTimeImmutable {
        DateTimeImmutable::now()
    }
}
