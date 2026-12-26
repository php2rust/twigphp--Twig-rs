//! ContainerRuntimeLoaderTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689.
//! Names and assertions are PHPUnit's. The PHPUnit mock of
//! `ContainerInterface` is a container that checks the id it is asked
//! for (`with()`) and counts the calls (`once()`, `never()`).
//!
//! Upstream: twig/twig tests/ContainerRuntimeLoaderTest.php

use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_container::{ContainerInterface, Throwable};
use twig::runtime_loader::{ContainerRuntimeLoader, RuntimeLoaderInterface};

use crate::factory_runtime_loader_test::assert_std_class;

/// `createMock(ContainerInterface::class)`: `has()` expects `id` and
/// returns `has`; `get()` expects `id` and returns a `stdClass`.
struct MockContainer {
    id: &'static [u8],
    has: bool,
    has_calls: AtomicUsize,
    get_calls: AtomicUsize,
}

impl MockContainer {
    const fn new(id: &'static [u8], has: bool) -> Self {
        Self {
            id,
            has,
            has_calls: AtomicUsize::new(0),
            get_calls: AtomicUsize::new(0),
        }
    }
}

impl ContainerInterface for MockContainer {
    fn get(&self, id: &[u8]) -> Result<Value, Throwable> {
        assert_eq!(self.id, id);
        self.get_calls.fetch_add(1, Ordering::Relaxed);
        Ok(StdClass::object(PhpArray::new()))
    }

    fn has(&self, id: &[u8]) -> bool {
        assert_eq!(self.id, id);
        self.has_calls.fetch_add(1, Ordering::Relaxed);
        self.has
    }
}

#[test]
fn testLoad() {
    let container = MockContainer::new(b"stdClass", true);

    let loader = ContainerRuntimeLoader::new(container);

    assert_std_class(loader.load("stdClass").unwrap().as_ref());
    assert_eq!(1, loader.container().has_calls.load(Ordering::Relaxed));
    assert_eq!(1, loader.container().get_calls.load(Ordering::Relaxed));
}

#[test]
fn testLoadUnknownRuntimeReturnsNull() {
    // `has()` returns null, which is false
    let container = MockContainer::new(b"Foo", false);

    let loader = ContainerRuntimeLoader::new(container);
    assert!(loader.load("Foo").unwrap().is_none());
    assert_eq!(1, loader.container().has_calls.load(Ordering::Relaxed));
    assert_eq!(0, loader.container().get_calls.load(Ordering::Relaxed));
}
