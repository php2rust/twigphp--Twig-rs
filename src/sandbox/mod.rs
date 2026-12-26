//! Ports of `src/Sandbox`: the security policy, the checker that the
//! compiled templates call, and the `Sandbox` facade.
//!
//! The `SecurityError` classes are kinds of [`crate::error::Error`]
//! (`ErrorKind::Security*`).
//!
//! Upstream: twig/twig src/Sandbox/SecurityPolicyInterface.php src/Sandbox/SourcePolicyInterface.php

#[allow(
    clippy::module_inception,
    reason = "the module of src/Sandbox/Sandbox.php"
)]
pub mod sandbox;
pub mod security_checker;
pub mod security_policy;

use php2rs_compatibility_tools::value::{PhpObject, Value, ops};
pub use sandbox::Sandbox;
pub use security_checker::SecurityChecker;
pub use security_policy::SecurityPolicy;

use crate::error::Error;
use crate::source::Source;

/// `SecurityPolicyInterface`.
pub trait SecurityPolicyInterface {
    /// `checkSecurity($tags, $filters, $functions, $tests)`.
    fn check_security(
        &self,
        tags: &[Vec<u8>],
        filters: &[Vec<u8>],
        functions: &[Vec<u8>],
        tests: &[Vec<u8>],
    ) -> Result<(), Error>;

    /// `checkMethodAllowed($obj, $method)`.
    fn check_method_allowed(&self, object: &dyn PhpObject, method: &[u8]) -> Result<(), Error>;

    /// `checkPropertyAllowed($obj, $property)`.
    fn check_property_allowed(&self, object: &dyn PhpObject, property: &[u8]) -> Result<(), Error>;

    /// `checkPropertyAllowed($obj, $property)` for an `ArrayAccess`
    /// offset, which PHP passes as it is (an object, an integer, ...).
    /// By default the offset is checked as a string;
    /// [`SecurityPolicy`] compares it as PHP's does (`in_array(...,
    /// true)`), so only a string offset can be allowed.
    fn check_property_value_allowed(
        &self,
        object: &dyn PhpObject,
        property: &Value,
    ) -> Result<(), Error> {
        let property = ops::to_string(property)?;
        self.check_property_allowed(object, property.as_bytes())
    }

    /// The policy as a [`SecurityPolicy`] (`$policy instanceof
    /// SecurityPolicy`).
    fn as_security_policy(&self) -> Option<&SecurityPolicy> {
        None
    }
}

/// `SourcePolicyInterface` (deprecated since Twig 3.27): turns the
/// sandbox on for some templates.
pub trait SourcePolicyInterface {
    /// `enableSandbox($source)`.
    fn enable_sandbox(&self, source: &Source) -> bool;
}

/// `$obj instanceof $class`.
pub(crate) fn instance_of(object: &dyn PhpObject, class: &str) -> bool {
    let class = class.trim_start_matches('\\');
    object.class().eq_ignore_ascii_case(class)
        || object.instance_of(class)
        || (class.eq_ignore_ascii_case("Stringable") && object.is_stringable())
        || (class.eq_ignore_ascii_case("Traversable") && object.traverse().is_some())
}
