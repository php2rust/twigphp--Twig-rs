//! Port of Twig\Extra\TwigExtraBundle\TwigExtraBundle.php: the bundle,
//! whose `build()` adds the two compiler passes.
//!
//! Upstream declares the class twice, with and without a `void` return
//! type on `build()` (symfony/http-kernel with or without
//! `KernelInterface::getShareDir()`); both do the same. PHP's
//! `Bundle::createContainerExtension()` finds
//! `Twig\Extra\TwigExtraBundle\DependencyInjection\TwigExtraExtension` by
//! name; here [`TwigExtraBundle`] returns it.
//!
//! Upstream: twig/extra-bundle TwigExtraBundle.php

#![expect(
    clippy::disallowed_types,
    reason = "symfony-dependency-injection shares a container extension as Arc<dyn ExtensionInterface>"
)]

use std::sync::Arc;

use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};

use crate::dependency_injection::TwigExtraExtension;
use crate::dependency_injection::compiler::{MissingExtensionSuggestorPass, TwigCachePoolPass};

/// `class TwigExtraBundle extends Bundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct TwigExtraBundle;

impl TwigExtraBundle {
    /// `TwigExtraBundle::class`.
    pub const CLASS: &'static str = "Twig\\Extra\\TwigExtraBundle\\TwigExtraBundle";

    /// `new TwigExtraBundle()`.
    pub fn new() -> Bundle<Self> {
        Bundle::new(Self::CLASS, Self)
    }
}

impl BundleSubclass for TwigExtraBundle {
    fn file_name(&self) -> String {
        "vendor://twig/extra-bundle/TwigExtraBundle.php".to_owned()
    }

    fn build(bundle: &Bundle<Self>, container: &mut ContainerBuilder) -> Result<()> {
        // parent::build($container) does nothing.
        let _ = bundle;

        container.add_compiler_pass(
            Pass::new(MissingExtensionSuggestorPass),
            PassType::BeforeOptimization,
            0,
        )?;
        // priority 64 so that it runs before Symfony's CachePoolPass (priority 32)
        container.add_compiler_pass(
            Pass::new(TwigCachePoolPass),
            PassType::BeforeOptimization,
            64,
        )?;
        Ok(())
    }

    fn create_container_extension(
        _bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(TwigExtraExtension::new())))
    }
}
