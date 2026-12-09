//! The profile calls of compiled templates: what PHP's generated code of
//! `EnterProfileNode` and `LeaveProfileNode` does.
//!
//! Upstream: twig/twig src/Profiler/Node/EnterProfileNode.php src/Profiler/Node/LeaveProfileNode.php

use std::rc::Rc;

use super::R;
use crate::environment::Environment;
use crate::error::Error;
use crate::extension::Extension;
use crate::extension::profiler::ProfilerHooks;
use crate::profiler::Profile;
use crate::template::Template;

/// The extension and the profile an `EnterProfileNode` entered (`$var`
/// and `$var_prof`).
pub struct Entered {
    extension: Rc<dyn Extension>,
    profile: Rc<Profile>,
}

/// `$var = $this->extensions[$extensionName];
/// $var->enter($var_prof = new Profile($this->getTemplateName(), $type, $name));`.
pub fn enter(
    env: &Environment,
    extension_name: &str,
    this: &Template,
    kind: &str,
    name: &[u8],
) -> R<Entered> {
    let extension = env.extension(extension_name)?;
    let profile = Rc::new(Profile::new(this.name(), kind, name));
    hooks(&extension)?.enter(&profile);
    Ok(Entered { extension, profile })
}

/// `$var->leave($var_prof);`.
pub fn leave(entered: &Entered) -> R<()> {
    hooks(&entered.extension)?.leave(&entered.profile);
    Ok(())
}

fn hooks(extension: &Rc<dyn Extension>) -> R<&dyn ProfilerHooks> {
    extension.profiler().ok_or_else(|| {
        Error::exception(
            "Error",
            format!("Call to undefined method {}::enter()", extension.name()),
        )
    })
}
