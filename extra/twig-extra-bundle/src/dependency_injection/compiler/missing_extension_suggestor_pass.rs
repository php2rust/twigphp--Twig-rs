//! Port of DependencyInjection/Compiler/MissingExtensionSuggestorPass.php:
//! in debug, the `twig` service registers the suggestor's callbacks.
//!
//! Upstream declares the class twice, for the `process()` return type the
//! running Symfony version wants; the port has one.
//!
//! Twig source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: twig/extra-bundle DependencyInjection/Compiler/MissingExtensionSuggestorPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::Reference;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;

/// `MissingExtensionSuggestorPass`.
#[derive(Debug, Default, Clone, Copy)]
pub struct MissingExtensionSuggestorPass;

impl MissingExtensionSuggestorPass {
    pub const CLASS: &'static str = "Twig\\Extra\\TwigExtraBundle\\DependencyInjection\\Compiler\\MissingExtensionSuggestorPass";
}

/// `[[new Reference('twig.missing_extension_suggestor'), $method]]`.
fn callback(method: &str) -> PhpArray {
    PhpArray::list([Value::Array(PhpArray::list([
        Value::from(Reference::new("twig.missing_extension_suggestor")),
        Value::from(method),
    ]))])
}

impl CompilerPassInterface for MissingExtensionSuggestorPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    /// `process($container)`.
    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.get_parameter("kernel.debug")?.is_truthy() {
            return Ok(());
        }
        let twig_definition = container.get_definition("twig")?;
        twig_definition.add_method_call(
            "registerUndefinedFilterCallback",
            callback("suggestFilter"),
            false,
        )?;
        twig_definition.add_method_call(
            "registerUndefinedFunctionCallback",
            callback("suggestFunction"),
            false,
        )?;
        twig_definition.add_method_call(
            "registerUndefinedTokenParserCallback",
            callback("suggestTag"),
            false,
        )?;
        Ok(())
    }
}
