//! Port of DependencyInjection/TwigExtraExtension.php: loads the service
//! definitions of the enabled extra packages.
//!
//! `TwigExtraExtensionTrait` only gives `load()` the return type the
//! running Symfony version wants; the port has one `load()`.
//!
//! Upstream's `getConfiguration()` is `Extension`'s, which finds the
//! `Configuration` class next to the extension by reflection; the port
//! returns it directly. `class_exists()` (is an extra package, or
//! league/commonmark, installed?) asks the container's class registry.
//!
//! Twig source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: twig/extra-bundle DependencyInjection/TwigExtraExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "symfony-rs's PhpFileLoader shares the container and its locator (Arc)"
)]

use std::mem;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_config::definition::ConfigurationInterface;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::{Error, Result};
use symfony_dependency_injection::extension::{Extension, ExtensionInterface};
use symfony_dependency_injection::loader::{PhpFileLoader, SharedContainer, from_config_error};

use super::Configuration;
use super::resources::{self, ResourcesLocator};
use crate::Extensions;

/// `CommonMarkConverter::class`.
pub const COMMON_MARK_CONVERTER: &str = "League\\CommonMark\\CommonMarkConverter";

/// `TwigExtraExtension`.
#[derive(Debug)]
pub struct TwigExtraExtension {
    base: Extension,
}

impl Default for TwigExtraExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl TwigExtraExtension {
    pub const CLASS: &'static str =
        "Twig\\Extra\\TwigExtraBundle\\DependencyInjection\\TwigExtraExtension";

    /// `new TwigExtraExtension()`.
    pub fn new() -> Self {
        Self {
            base: Extension::new(Self::CLASS),
        }
    }

    /// `doLoad($configs, $container)`.
    fn do_load(&self, configs: &[PhpArray], container: &mut ContainerBuilder) -> Result<()> {
        let configuration = Configuration::new(container.class_registry());
        let config = self.base.process_configuration(&configuration, configs)?;

        // The loader works on a shared container: the builder moves into
        // one for the time of the loads, and back out.
        let shared = Arc::new(Mutex::new(mem::take(container)));
        let result = self.load_files(&shared, &config);
        *container = Arc::into_inner(shared)
            .ok_or_else(|| Error::logic("The container is still in use by the loader."))?
            .into_inner()
            .map_err(|_| poisoned())?;
        result
    }

    fn load_files(&self, container: &SharedContainer, config: &PhpArray) -> Result<()> {
        let loader = PhpFileLoader::new(
            container.clone(),
            Arc::new(ResourcesLocator::new()),
            None,
            false,
        );
        resources::register(&loader);
        let load = |name: &str| {
            loader
                .load(&Value::from(name), None)
                .map(drop)
                .map_err(|e| from_config_error(&e))
        };
        let lock = || container.lock().map_err(|_| poisoned());

        let debug = lock()?.get_parameter("kernel.debug")?;
        if debug.is_truthy() {
            load("suggestor.php")?;
        }

        for (extension, _) in Extensions::get_classes() {
            let extension_config = match config.get(&Key::from(extension)) {
                Some(Value::Array(a)) => a.clone(),
                _ => PhpArray::new(),
            };
            let enabled = {
                let container = lock()?;
                // $this->isConfigEnabled($container, $config[$extension])
                self.base.is_config_enabled(&container, &extension_config)?
            };
            if !enabled {
                continue;
            }
            load(&format!("{extension}.php"))?;

            if extension == "markdown"
                && lock()?
                    .class_registry()
                    .class(COMMON_MARK_CONVERTER)
                    .is_some()
            {
                load("markdown_league.php")?;

                let container = lock()?;
                if container.has_definition("twig.markdown.league_common_mark_converter_factory") {
                    let commonmark = config
                        .get(&Key::from("commonmark"))
                        .cloned()
                        .unwrap_or_else(|| Value::Array(PhpArray::new()));
                    container
                        .get_definition("twig.markdown.league_common_mark_converter_factory")?
                        .set_argument("$config", commonmark);
                }
            }
        }
        Ok(())
    }
}

/// A loader that panicked while holding the container.
fn poisoned() -> Error {
    Error::logic("The container's lock is poisoned: a loader panicked.")
}

impl ExtensionInterface for TwigExtraExtension {
    fn class(&self) -> &str {
        self.base.class()
    }

    /// `load($configs, $container)` (`TwigExtraExtensionTrait`).
    fn load(&self, configs: &[PhpArray], container: &mut ContainerBuilder) -> Result<()> {
        self.do_load(configs, container)
    }

    /// `getAlias()`: `twig_extra`.
    fn get_alias(&self) -> String {
        self.base.get_alias().unwrap_or_default()
    }

    fn is_extension(&self) -> bool {
        true
    }

    fn get_processed_configs(&self) -> Option<Vec<PhpArray>> {
        Some(self.base.get_processed_configs())
    }

    fn get_configuration_class(
        &self,
        _config: &[PhpArray],
        _container: &mut ContainerBuilder,
    ) -> Option<String> {
        Some(Configuration::CLASS.to_string())
    }

    fn get_configuration(
        &self,
        _config: &[PhpArray],
        container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        Some(Box::new(Configuration::new(container.class_registry())))
    }
}
