//! Port of Twig\Extension\RuntimeExtensionInterface.php.
//!
//! The marker of a runtime class, the object a callable runs on
//! (`[SomeRuntime::class, 'method']`), which a runtime loader creates on
//! first use. twig-bundle tags a service of this interface `twig.runtime`.
//!
//! Upstream: twig/twig src/Extension/RuntimeExtensionInterface.php

/// The interface's class name.
pub const RUNTIME_EXTENSION_INTERFACE: &str = "Twig\\Extension\\RuntimeExtensionInterface";

/// `RuntimeExtensionInterface`: a runtime class. It has no methods; a
/// runtime is found by its class ([`crate::Environment::runtime_of`]).
pub trait RuntimeExtensionInterface {}
