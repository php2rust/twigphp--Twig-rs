//! Port of Twig\MacroNamespace.php: the macros of a template, as `import`
//! and `from` make them available, with the lookup through the parents.
//!
//! Upstream: twig/twig src/MacroNamespace.php

use std::fmt;
use std::rc::Rc;
#[expect(
    clippy::disallowed_types,
    reason = "shared PHP object handles and template sources (see the items that use it)"
)]
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_deprecation_contracts::trigger_deprecation;

use crate::environment::Environment;
use crate::error::Error;
use crate::source::Source;
use crate::template::{Context, Template};
use crate::twig_macro::TwigMacro;

/// A macro name as given, and as declared.
type NamePair = (Vec<u8>, Vec<u8>);

/// `Twig\MacroNamespace`.
pub struct MacroNamespace {
    template: Rc<Template>,
    macros: Rc<[TwigMacro]>,
}

impl fmt::Debug for MacroNamespace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MacroNamespace")
            .field("template", &self.template)
            .finish_non_exhaustive()
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

impl MacroNamespace {
    pub const fn new(template: Rc<Template>, macros: Rc<[TwigMacro]>) -> Self {
        Self { template, macros }
    }

    /// `has($name, $context)`.
    pub fn has(&self, env: &Environment, name: &[u8], context: &Context) -> Result<bool, Error> {
        if let Some((declared, template_name)) = self.find_declared_name(env, name, context)? {
            if declared != name {
                trigger_deprecation(
                    b"twig/twig",
                    b"3.29",
                    format!(
                        "Testing whether the macro \"{}\" (defined in template \"{}\") is defined as \"{}\" is deprecated; macro names will be case-sensitive in Twig 4.0 and this test will return false.",
                        text(&declared),
                        text(&template_name),
                        text(name)
                    )
                    .as_bytes(),
                );
            }
            return Ok(true);
        }
        let Some(bare) = name.strip_prefix(b"macro_") else {
            return Ok(false);
        };
        if self.find_declared_name(env, bare, context)?.is_none() {
            return Ok(false);
        }
        trigger_deprecation(
            b"twig/twig",
            b"3.29",
            format!(
                "Testing whether the macro \"{}\" is defined via the \"macro_\"-prefixed name \"{}\" is deprecated; pass the bare macro name to \"Twig\\Node\\Expression\\MacroReferenceExpression\" instead.",
                text(bare),
                text(name)
            )
            .as_bytes(),
        );
        Ok(true)
    }

    /// `call($name, $arguments, $context, $line, $source)`.
    #[expect(
        clippy::disallowed_types,
        reason = "the template Source is shared by its tokens, nodes, errors and template, like the PHP object"
    )]
    pub fn call(
        &self,
        env: &Environment,
        name: &[u8],
        arguments: &PhpArray,
        context: &Context,
        line: i64,
        source: &Source,
    ) -> Result<Value, Error> {
        if let Some(found) = self.get_declared(env, name)? {
            return found.call_legacy(&self.template, env, arguments, source, line);
        }
        if let Some(parent) = self.parent(env, context)?
            && let Some((template, found)) = parent.resolve(env, name, context)?
        {
            return found.call_legacy(&template, env, arguments, source, line);
        }
        if let Some(bare) = name.strip_prefix(b"macro_")
            && let Some((template, found)) = self.resolve(env, bare, context)?
        {
            trigger_deprecation(
                b"twig/twig",
                b"3.29",
                format!(
                    "Calling the macro \"{}\" via the \"macro_\"-prefixed name \"{}\" is deprecated; pass the bare macro name to \"Twig\\Node\\Expression\\MacroReferenceExpression\" instead.",
                    text(bare),
                    text(name)
                )
                .as_bytes(),
            );
            return found.call_legacy(&template, env, arguments, source, line);
        }
        Err(Error::runtime(
            format!(
                "Macro \"{}\" is not defined in template \"{}\".",
                text(name),
                text(self.template.name())
            ),
            line,
            Some(Arc::new(source.clone())),
        ))
    }

    fn find_declared_name(
        &self,
        env: &Environment,
        name: &[u8],
        context: &Context,
    ) -> Result<Option<NamePair>, Error> {
        let mut namespace: Option<Rc<Self>> = None;
        loop {
            let current = namespace.as_deref().unwrap_or(self);
            if current.macros.iter().any(|m| m.name() == name) {
                return Ok(Some((name.to_vec(), current.template.name().to_vec())));
            }
            if let Some(m) = current
                .macros
                .iter()
                .find(|m| m.name().eq_ignore_ascii_case(name))
            {
                return Ok(Some((m.name().to_vec(), current.template.name().to_vec())));
            }
            match current.parent(env, context)? {
                Some(parent) => namespace = Some(parent),
                None => return Ok(None),
            }
        }
    }

    /// `getDeclared($name)`: the macro, after the template's sandbox
    /// check against the current policy.
    fn get_declared(&self, env: &Environment, name: &[u8]) -> Result<Option<&TwigMacro>, Error> {
        if let Some(m) = self.macros.iter().find(|m| m.name() == name) {
            self.template.ensure_security_checked(env)?;
            return Ok(Some(m));
        }
        let Some(m) = self
            .macros
            .iter()
            .find(|m| m.name().eq_ignore_ascii_case(name))
        else {
            return Ok(None);
        };
        trigger_deprecation(
            b"twig/twig",
            b"3.29",
            format!(
                "Calling the macro \"{}\" (defined in template \"{}\") as \"{}\" is deprecated; macro names will be case-sensitive in Twig 4.0.",
                text(m.name()),
                text(self.template.name()),
                text(name)
            )
            .as_bytes(),
        );
        self.template.ensure_security_checked(env)?;
        Ok(Some(m))
    }

    fn resolve(
        &self,
        env: &Environment,
        name: &[u8],
        context: &Context,
    ) -> Result<Option<(Rc<Template>, TwigMacro)>, Error> {
        let mut namespace: Option<Rc<Self>> = None;
        loop {
            let current = namespace.as_deref().unwrap_or(self);
            if let Some(m) = current.get_declared(env, name)? {
                return Ok(Some((Rc::clone(&current.template), m.clone())));
            }
            match current.parent(env, context)? {
                Some(parent) => namespace = Some(parent),
                None => return Ok(None),
            }
        }
    }

    fn parent(&self, env: &Environment, context: &Context) -> Result<Option<Rc<Self>>, Error> {
        Ok(self
            .template
            .get_parent(env, context)?
            .map(|parent| parent.macro_namespace()))
    }
}
