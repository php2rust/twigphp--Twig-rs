//! The runtime loaders: the objects that a template's runtime callables
//! (`[SomeRuntime::class, 'method']`) run on, created on first use.
//!
//! A runtime is an `Rc<dyn Any>`, which the Rust function of a callable
//! downcasts to its type ([`crate::Environment::runtime_of`]). PHP's
//! factories may throw; here they return a `Result`. A PSR-11 container
//! gives a [`Value`], so the runtime of a [`ContainerRuntimeLoader`] is
//! that `Value`.
//!
//! Upstream: twig/twig src/RuntimeLoader/RuntimeLoaderInterface.php src/RuntimeLoader/FactoryRuntimeLoader.php src/RuntimeLoader/ContainerRuntimeLoader.php

use std::any::Any;
use std::rc::Rc;

use php2rs_compatibility_tools::value::Value;
use psr_container::ContainerInterface;

use crate::error::Error;

/// A runtime object.
pub type Runtime = Rc<dyn Any>;

/// A `FactoryRuntimeLoader` factory: makes the runtime of its class.
pub type RuntimeFactory = Box<dyn Fn() -> Result<Runtime, Error>>;

/// `RuntimeLoaderInterface`.
pub trait RuntimeLoaderInterface {
    /// `load($class)`: the runtime of this class, `None` when the loader
    /// does not know it.
    fn load(&self, class: &str) -> Result<Option<Runtime>, Error>;
}

/// `FactoryRuntimeLoader`: a factory for each class name.
#[derive(Default)]
pub struct FactoryRuntimeLoader {
    map: Vec<(String, RuntimeFactory)>,
}

impl FactoryRuntimeLoader {
    /// `new FactoryRuntimeLoader($map)`: class names and their factories.
    #[must_use]
    pub fn new(map: Vec<(String, RuntimeFactory)>) -> Self {
        Self { map }
    }

    /// One more class and its factory (`$map[$class] = $factory`): a
    /// class given twice keeps the last factory, as a PHP array does.
    #[must_use]
    pub fn with(
        mut self,
        class: &str,
        factory: impl Fn() -> Result<Runtime, Error> + 'static,
    ) -> Self {
        self.map.retain(|(c, _)| c != class);
        self.map.push((class.to_owned(), Box::new(factory)));
        self
    }
}

impl RuntimeLoaderInterface for FactoryRuntimeLoader {
    fn load(&self, class: &str) -> Result<Option<Runtime>, Error> {
        match self.map.iter().rev().find(|(c, _)| c == class) {
            Some((_, factory)) => factory().map(Some),
            None => Ok(None),
        }
    }
}

/// `ContainerRuntimeLoader`: the runtimes of a PSR-11 container, by class
/// name as the service id.
pub struct ContainerRuntimeLoader<C: ContainerInterface> {
    container: C,
}

impl<C: ContainerInterface> ContainerRuntimeLoader<C> {
    /// `new ContainerRuntimeLoader($container)`.
    pub const fn new(container: C) -> Self {
        Self { container }
    }

    /// The container.
    pub const fn container(&self) -> &C {
        &self.container
    }
}

impl<C: ContainerInterface> RuntimeLoaderInterface for ContainerRuntimeLoader<C> {
    /// `$container->has($class) ? $container->get($class) : null`; the
    /// runtime is the [`Value`] the container gives. An exception of the
    /// container is thrown on, as an `Error` of its message.
    fn load(&self, class: &str) -> Result<Option<Runtime>, Error> {
        if !self.container.has(class.as_bytes()) {
            return Ok(None);
        }
        let value: Value = self.container.get(class.as_bytes()).map_err(|e| {
            Error::exception(psr_container::CONTAINER_EXCEPTION_INTERFACE, e.to_string())
        })?;
        Ok(Some(Rc::new(value)))
    }
}
