//! Port of Twig\Sandbox\SecurityChecker.php: the sandbox state and the
//! checks that compiled templates run.
//!
//! Not ported: the deprecation for a policy whose `checkSecurity()` takes
//! no `$tests` argument (a Rust policy always takes it), and
//! `ReflectionReference` (a Rust array holds no PHP references, so an
//! array cannot contain itself).
//!
//! Upstream: twig/twig src/Sandbox/SecurityChecker.php

use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;
#[expect(
    clippy::disallowed_types,
    reason = "shared PHP object handles and template sources (see the items that use it)"
)]
use std::sync::Arc;

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value};

use super::{SecurityPolicyInterface, SourcePolicyInterface, instance_of};
use crate::environment::Environment;
use crate::error::{Error, ErrorKind};
use crate::runtime::iteration;
use crate::source::Source;

/// `SecurityChecker`.
pub struct SecurityChecker {
    policy: RefCell<Rc<dyn SecurityPolicyInterface>>,
    sandboxed_globally: bool,
    source_policy: Option<Rc<dyn SourcePolicyInterface>>,
    sandboxed: Cell<bool>,
    sandbox_depth: Cell<usize>,
}

impl fmt::Debug for SecurityChecker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SecurityChecker")
            .field("sandboxed_globally", &self.sandboxed_globally)
            .field("sandboxed", &self.sandboxed.get())
            .finish_non_exhaustive()
    }
}

/// Objects already checked, by address (`SplObjectStorage`).
type Seen = Vec<*const ()>;

#[expect(
    clippy::disallowed_types,
    reason = "php-value's Object is Arc<dyn PhpObject>: PHP object handles are shared"
)]
fn address(object: &Arc<dyn PhpObject>) -> *const () {
    Arc::as_ptr(object).cast::<()>()
}

impl SecurityChecker {
    /// `new SecurityChecker($policy, $sandboxedGlobally, $sourcePolicy)`.
    pub fn new(
        policy: Rc<dyn SecurityPolicyInterface>,
        sandboxed_globally: bool,
        source_policy: Option<Rc<dyn SourcePolicyInterface>>,
    ) -> Self {
        Self {
            policy: RefCell::new(policy),
            sandboxed_globally,
            source_policy,
            sandboxed: Cell::new(false),
            sandbox_depth: Cell::new(0),
        }
    }

    /// `setSandboxed()`: the state of the deprecated `enableSandbox()` and
    /// `disableSandbox()` methods.
    pub fn set_sandboxed(&self, sandboxed: bool) {
        self.sandboxed.set(sandboxed);
    }

    /// `enterSandbox()`: a section sandboxed by the deprecated `sandbox`
    /// tag or `sandboxed` argument of `include()`. Sections are counted, so
    /// that leaving one does not disable the sandbox for another.
    pub fn enter_sandbox(&self) {
        self.sandbox_depth.update(|depth| depth + 1);
    }

    /// `leaveSandbox()`: leaves a section entered with `enterSandbox()`.
    pub fn leave_sandbox(&self) {
        self.sandbox_depth.update(|depth| depth.saturating_sub(1));
    }

    /// `isSandboxed($source)`.
    #[must_use]
    pub fn is_sandboxed(&self, source: Option<&Source>) -> bool {
        self.sandboxed_globally
            || self.sandboxed.get()
            || self.sandbox_depth.get() > 0
            || self.is_source_sandboxed(source)
    }

    /// `isSandboxedGlobally()`.
    #[must_use]
    pub const fn is_sandboxed_globally(&self) -> bool {
        self.sandboxed_globally
    }

    fn is_source_sandboxed(&self, source: Option<&Source>) -> bool {
        match (source, &self.source_policy) {
            (Some(source), Some(policy)) => policy.enable_sandbox(source),
            _ => false,
        }
    }

    /// `setSecurityPolicy()`.
    pub fn set_security_policy(&self, policy: Rc<dyn SecurityPolicyInterface>) {
        *self.policy.borrow_mut() = policy;
    }

    /// `getSecurityPolicy()`.
    #[must_use]
    pub fn security_policy(&self) -> Rc<dyn SecurityPolicyInterface> {
        Rc::clone(&self.policy.borrow())
    }

    /// `checkSecurity($tags, $filters, $functions, $tests, $source)`.
    #[expect(
        clippy::disallowed_types,
        reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
    )]
    pub fn check_security(
        &self,
        tags: &[Vec<u8>],
        filters: &[Vec<u8>],
        functions: &[Vec<u8>],
        tests: &[Vec<u8>],
        source: Option<&Arc<Source>>,
    ) -> Result<(), Error> {
        if !self.is_sandboxed(source.map(AsRef::as_ref)) {
            return Ok(());
        }
        self.security_policy()
            .check_security(tags, filters, functions, tests)
            .map_err(|mut e| {
                if e.kind().is_security_error() {
                    e.set_source_context(source.cloned());
                }
                e
            })
    }

    /// `checkMethodAllowed($obj, $method, $lineno, $source)`.
    #[expect(
        clippy::disallowed_types,
        reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
    )]
    pub fn check_method_allowed(
        &self,
        object: &dyn PhpObject,
        method: &[u8],
        lineno: i64,
        source: Option<&Arc<Source>>,
    ) -> Result<(), Error> {
        if !self.is_sandboxed(source.map(AsRef::as_ref)) {
            return Ok(());
        }
        self.security_policy()
            .check_method_allowed(object, method)
            .map_err(|e| located(e, ErrorKind::SecurityNotAllowedMethod, lineno, source))
    }

    /// `checkPropertyAllowed($obj, $property, $lineno, $source)`.
    #[expect(
        clippy::disallowed_types,
        reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
    )]
    pub fn check_property_allowed(
        &self,
        object: &dyn PhpObject,
        property: &[u8],
        lineno: i64,
        source: Option<&Arc<Source>>,
    ) -> Result<(), Error> {
        if !self.is_sandboxed(source.map(AsRef::as_ref)) {
            return Ok(());
        }
        self.security_policy()
            .check_property_allowed(object, property)
            .map_err(|e| located(e, ErrorKind::SecurityNotAllowedProperty, lineno, source))
    }

    /// `checkPropertyAllowed($obj, $property, $lineno, $source)` for an
    /// `ArrayAccess` offset, passed as it is (see
    /// [`SecurityPolicyInterface::check_property_value_allowed`]).
    #[expect(
        clippy::disallowed_types,
        reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
    )]
    pub fn check_property_value_allowed(
        &self,
        object: &dyn PhpObject,
        property: &Value,
        lineno: i64,
        source: Option<&Arc<Source>>,
    ) -> Result<(), Error> {
        if !self.is_sandboxed(source.map(AsRef::as_ref)) {
            return Ok(());
        }
        self.security_policy()
            .check_property_value_allowed(object, property)
            .map_err(|e| located(e, ErrorKind::SecurityNotAllowedProperty, lineno, source))
    }

    /// `ensureToStringAllowed($obj, $lineno, $source)`: checks
    /// `__toString()` on a `Stringable` object and on what an array or a
    /// `Traversable` holds; an `Iterator` is read into an array, which is
    /// returned in its place (unless the iterator is `Stringable`).
    #[expect(
        clippy::disallowed_types,
        reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
    )]
    pub fn ensure_to_string_allowed(
        &self,
        env: &Environment,
        value: Value,
        lineno: i64,
        source: Option<&Arc<Source>>,
    ) -> Result<Value, Error> {
        self.do_ensure_to_string_allowed(env, value, lineno, source, &mut Vec::new())
    }

    /// `ensureSpreadAllowed($obj, $lineno, $source)`: a spread operand
    /// read into an array, with the policy run on every element.
    #[expect(
        clippy::disallowed_types,
        reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
    )]
    pub fn ensure_spread_allowed(
        &self,
        env: &Environment,
        value: Value,
        lineno: i64,
        source: Option<&Arc<Source>>,
    ) -> Result<Value, Error> {
        let mut seen = Vec::new();
        let array = match &value {
            Value::Object(o) if instance_of(&**o, "Traversable") => {
                seen.push(address(o));
                unpack(env, &value)?
            }
            Value::Array(a) => a.clone(),
            _ => return Ok(value),
        };
        self.ensure_to_string_allowed_for_array(env, &array, lineno, source, &mut seen)?;
        Ok(Value::Array(array))
    }

    #[expect(
        clippy::disallowed_types,
        reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
    )]
    fn do_ensure_to_string_allowed(
        &self,
        env: &Environment,
        value: Value,
        lineno: i64,
        source: Option<&Arc<Source>>,
        seen: &mut Seen,
    ) -> Result<Value, Error> {
        if let Value::Array(array) = &value {
            self.ensure_to_string_allowed_for_array(env, array, lineno, source, seen)?;
            return Ok(value);
        }
        if !self.is_sandboxed(source.map(AsRef::as_ref)) {
            return Ok(value);
        }
        let Value::Object(object) = &value else {
            return Ok(value);
        };
        if instance_of(&**object, "Stringable") {
            self.security_policy()
                .check_method_allowed(&**object, b"__toString")
                .map_err(|e| located(e, ErrorKind::SecurityNotAllowedMethod, lineno, source))?;
        }
        if !instance_of(&**object, "Traversable") {
            return Ok(value);
        }
        if seen.contains(&address(object)) {
            return Ok(value);
        }
        seen.push(address(object));
        if instance_of(&**object, "IteratorAggregate") {
            for (_, element) in iteration::pairs(env, &value)? {
                self.do_ensure_to_string_allowed(env, element, lineno, source, seen)?;
            }
            return Ok(value);
        }
        let pairs = iteration::pairs(env, &value)?;
        let values = PhpArray::list(pairs.iter().map(|(_, v)| v.clone()));
        self.ensure_to_string_allowed_for_array(env, &values, lineno, source, seen)?;
        if instance_of(&**object, "Stringable") {
            return Ok(value);
        }
        Ok(replay(pairs))
    }

    #[expect(
        clippy::disallowed_types,
        reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
    )]
    fn ensure_to_string_allowed_for_array(
        &self,
        env: &Environment,
        array: &PhpArray,
        lineno: i64,
        source: Option<&Arc<Source>>,
        seen: &mut Seen,
    ) -> Result<(), Error> {
        for (_, element) in array.iter() {
            if !element.is_truthy() {
                continue;
            }
            match element {
                Value::Array(inner) => {
                    self.ensure_to_string_allowed_for_array(env, inner, lineno, source, seen)?;
                }
                _ => {
                    self.do_ensure_to_string_allowed(env, element.clone(), lineno, source, seen)?;
                }
            }
        }
        Ok(())
    }
}

/// `[...$value]`: integer keys are numbered again, a repeated string key
/// takes the last value.
fn unpack(env: &Environment, value: &Value) -> Result<PhpArray, Error> {
    let mut array = PhpArray::new();
    for (key, value) in iteration::pairs(env, value)? {
        match key {
            Value::Int(_) => {
                let _ = array.push(value);
            }
            Value::String(key) => array.insert(Key::from_bytes(key.as_bytes()), value),
            _ => {
                return Err(Error::exception(
                    "Error",
                    "Keys must be of type int|string during array unpacking",
                ));
            }
        }
    }
    Ok(array)
}

/// `replay($keys, $values)`: the items as an array, or as a rewindable
/// iterator when an array cannot hold all of them with their keys.
fn replay(pairs: Vec<(Value, Value)>) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in &pairs {
        let key = match key {
            Value::Int(i) => Key::Int(*i),
            Value::String(s) => Key::from_bytes(s.as_bytes()),
            _ => break,
        };
        array.insert(key, value.clone());
    }
    if array.len() == pairs.len() {
        Value::Array(array)
    } else {
        Value::new_object(Replay(pairs))
    }
}

/// The anonymous `\Iterator` class of `replay()`.
#[derive(Debug)]
struct Replay(Vec<(Value, Value)>);

impl PhpObject for Replay {
    fn class(&self) -> &'static str {
        "Iterator@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        matches!(class.trim_start_matches('\\'), "Iterator" | "Traversable")
    }

    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        Some(Ok(self.0.clone()))
    }
}

/// `catch (SecurityNotAllowed<X>Error $e) { $e->setSourceContext($source);
/// $e->setTemplateLine($lineno); }`.
#[expect(
    clippy::disallowed_types,
    reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
)]
fn located(mut e: Error, kind: ErrorKind, lineno: i64, source: Option<&Arc<Source>>) -> Error {
    if e.kind() == kind {
        e.set_source_context(source.cloned());
        e.set_template_line(lineno);
    }
    e
}
