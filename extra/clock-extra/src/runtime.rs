//! The Rust functions compiled templates call for `ClockExtension`'s
//! methods: on the registered extension, or on the one a runtime loader
//! makes.
//!
//! Upstream: twig/clock-extra ClockExtension.php

use std::rc::Rc;

use php2rs_compatibility_tools::value::Value;
use twig::Error;
use twig::runtime::{Call, R};

use crate::callables::CLASS;
use crate::extension::ClockExtension;

fn extension(call: &Call<'_>) -> Result<Rc<ClockExtension>, Error> {
    call.env.runtime_of(CLASS)
}

/// The `now` function.
///
/// # Errors
///
/// As [`ClockExtension::now`].
pub fn now(call: &Call<'_>, _arguments: Vec<Value>) -> R {
    Ok(Value::new_object(extension(call)?.now(call.env)?))
}

/// The `today` function.
///
/// # Errors
///
/// As [`ClockExtension::today`].
pub fn today(call: &Call<'_>, _arguments: Vec<Value>) -> R {
    Ok(Value::new_object(extension(call)?.today(call.env)?))
}
