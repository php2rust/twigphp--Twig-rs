//! Port of twig/clock-extra: the `now()` and `today()` functions, which
//! give templates the current time of a PSR-20 clock.
//!
//! Upstream: none

pub mod callables;
pub mod extension;
pub mod native_clock;
pub mod runtime;

pub use extension::ClockExtension;
pub use native_clock::NativeClock;
