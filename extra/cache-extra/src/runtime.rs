//! Port of `CacheRuntime`, and the Rust functions compiled `{% cache %}`
//! tags call: `$this->env->getRuntime(CacheRuntime::class)->getCache()`
//! ([`load`]), then its `get()` with the closure ([`get`]).
//!
//! Upstream: twig/cache-extra extra/cache-extra/CacheRuntime.php

use std::error::Error as StdError;
use std::rc::Rc;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use psr_cache::Throwable;
use symfony_cache::CacheItem;
use symfony_cache::exception::Exception;
use symfony_cache_contracts::{CacheInterface, ItemInterface};
use twig::runtime_loader::Runtime;
use twig::{Environment, Error};

/// The runtime's class.
pub const CLASS: &str = "Twig\\Extra\\Cache\\CacheRuntime";

/// A pool of symfony-cache items, as `CacheInterface $cache`.
pub type Cache = Rc<dyn CacheInterface<Item = CacheItem>>;

/// `CacheRuntime`.
pub struct CacheRuntime {
    cache: Cache,
    class: String,
}

impl CacheRuntime {
    /// `new CacheRuntime($cache)`. `class` is the pool's PHP class
    /// (`ArrayAdapter::CLASS`), which PHP's `TypeError` for a key that
    /// is not a string names.
    pub fn new(cache: Cache, class: impl Into<String>) -> Self {
        Self {
            cache,
            class: class.into(),
        }
    }

    /// `getCache()`.
    #[must_use]
    pub const fn get_cache(&self) -> &Cache {
        &self.cache
    }
}

/// The item the callback of a `{% cache %}` tag gets (PHP's
/// `ItemInterface $item`), with the methods the compiled tag calls.
pub struct Item<'a>(&'a mut CacheItem);

impl Item<'_> {
    /// `$item->tag($tags)`.
    pub fn tag(&mut self, tags: &Value) -> Result<(), Error> {
        self.0.tag(tags).map(drop).map_err(|e| thrown(&e))
    }

    /// `$item->expiresAfter($time)`.
    pub fn expires_after(&mut self, time: &Value) -> Result<(), Error> {
        self.0
            .expires_after_value(time)
            .map(drop)
            .map_err(|e| thrown(&e))
    }
}

/// A pool's exception as the template sees it: its class and message.
fn thrown(error: &Throwable) -> Error {
    let error: &(dyn StdError + Send + Sync + 'static) = error.as_ref();
    if let Some(exception) = Exception::of(error) {
        return Error::exception(exception.class(), exception.message.clone());
    }
    if let Some(thrown) = error.downcast_ref::<Thrown>() {
        return Error::exception(thrown.class.clone(), thrown.message.as_bytes().to_vec());
    }
    Error::exception("Exception", error.to_string())
}

/// `getRuntime(CacheRuntime::class)`.
pub fn load(env: &Environment) -> Result<Runtime, Error> {
    env.runtime(CLASS)
}

/// `$key` as `get(string $key)` takes it in PHP's coercive typing mode:
/// scalars and `Stringable` objects become strings; `null`, arrays,
/// resources and other objects are a `TypeError`.
fn key_bytes(class: &str, key: &Value) -> Result<Vec<u8>, Error> {
    let string = if key.is_scalar_or_stringable() {
        key.to_php_string_or_stringable()
    } else {
        None
    };
    string.map(|s| s.as_bytes().to_vec()).ok_or_else(|| {
        Error::exception(
            "TypeError",
            format!(
                "{class}::get(): Argument #1 ($key) must be of type string, {} given",
                key.debug_type()
            ),
        )
    })
}

/// `getCache()->get($key, function (ItemInterface $item) use (...) {
/// ... })`: the cached value of the key, or the one `callback` renders
/// on a miss. An error of the callback is given back as it is.
pub fn get(
    runtime: &Runtime,
    key: &Value,
    callback: &mut dyn FnMut(&mut Item<'_>) -> Result<Value, Error>,
) -> Result<Value, Error> {
    let Some(runtime) = runtime.downcast_ref::<CacheRuntime>() else {
        return Err(Error::logic(format!(
            "The \"{CLASS}\" runtime is not a {CLASS}."
        )));
    };
    let key = key_bytes(&runtime.class, key)?;
    let mut failure = None;
    let result = runtime.cache.get(
        &key,
        &mut |item, _save| {
            callback(&mut Item(item)).map_err(|e| {
                failure = Some(e);
                Throwable::from(Box::<dyn StdError + Send + Sync>::from(
                    "the template failed",
                ))
            })
        },
        None,
        &mut PhpArray::new(),
    );
    result.map_err(|e| failure.take().unwrap_or_else(|| thrown(&e)))
}
