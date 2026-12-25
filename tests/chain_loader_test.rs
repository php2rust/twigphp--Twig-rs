//! Loader/ChainTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689.
//! Names and assertions are PHPUnit's. `testExists` counts the calls the
//! PHPUnit mocks expect with a loader that records them.
//! `__DIR__` is `tests/data/twig/tests/Loader`, where upstream's fixtures
//! are.
//!
//! Upstream: twig/twig tests/Loader/ChainTest.php

use std::cell::Cell;
use std::rc::Rc;

use twig::loader::{ArrayLoader, ChainLoader, FilesystemLoader, Loader};
use twig::{Error, ErrorKind, Source};

fn array(templates: &[(&str, &str)]) -> Rc<dyn Loader> {
    Rc::new(ArrayLoader::new(templates.iter().copied()))
}

#[test]
fn testGetSourceContext() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/twig/tests/Loader/../Fixtures"
    );
    let loader = ChainLoader::new([
        array(&[("foo", "bar")]),
        array(&[("errors/index.html", "baz")]),
        Rc::new(FilesystemLoader::new([path], None).unwrap()),
    ]);

    assert_eq!("foo", loader.get_source_context(b"foo").unwrap().name());
    assert_eq!(b"", loader.get_source_context(b"foo").unwrap().path());

    let source = loader.get_source_context(b"errors/index.html").unwrap();
    assert_eq!("errors/index.html", source.name());
    assert_eq!(b"", source.path());
    assert_eq!(b"baz", source.code());

    let source = loader.get_source_context(b"errors/base.html").unwrap();
    assert_eq!("errors/base.html", source.name());
    assert_eq!(
        dunce::canonicalize(format!("{path}/errors/base.html")).unwrap(),
        dunce::canonicalize(String::from_utf8_lossy(source.path()).as_ref()).unwrap()
    );
    assert_ne!(b"baz", source.code());
}

#[test]
fn testGetSourceContextWhenTemplateDoesNotExist() {
    let loader = ChainLoader::new([]);

    let e = loader.get_source_context(b"foo").unwrap_err();
    assert_eq!(ErrorKind::Loader, e.kind());
    assert_eq!(b"Template \"foo\" is not defined.", e.message());
}

#[test]
fn testGetCacheKey() {
    let loader = ChainLoader::new([
        array(&[("foo", "bar")]),
        array(&[("foo", "foobar"), ("bar", "foo")]),
    ]);

    assert_eq!(b"foo:bar", loader.get_cache_key(b"foo").unwrap().as_slice());
    assert_eq!(b"bar:foo", loader.get_cache_key(b"bar").unwrap().as_slice());
}

#[test]
fn testGetCacheKeyWhenTemplateDoesNotExist() {
    let loader = ChainLoader::new([]);

    let e = loader.get_cache_key(b"foo").unwrap_err();
    assert_eq!(ErrorKind::Loader, e.kind());
}

#[test]
fn testAddLoader() {
    let fooLoader = array(&[("foo", "foo:code")]);
    let barLoader = array(&[("bar", "bar:code")]);
    let bazLoader = array(&[("baz", "baz:code")]);
    let quxLoader = array(&[("qux", "qux:code")]);

    let loader = ChainLoader::new([Rc::clone(&fooLoader), Rc::clone(&barLoader)]);

    loader.add_loader(Rc::clone(&bazLoader));
    loader.add_loader(Rc::clone(&quxLoader));

    assert_eq!(
        b"foo:code",
        loader.get_source_context(b"foo").unwrap().code()
    );
    assert_eq!(
        b"bar:code",
        loader.get_source_context(b"bar").unwrap().code()
    );
    assert_eq!(
        b"baz:code",
        loader.get_source_context(b"baz").unwrap().code()
    );
    assert_eq!(
        b"qux:code",
        loader.get_source_context(b"qux").unwrap().code()
    );

    let expected = [fooLoader, barLoader, bazLoader, quxLoader];
    assert_eq!(expected.len(), loader.loaders().len());
    for (expected, actual) in expected.iter().zip(loader.loaders()) {
        assert!(Rc::ptr_eq(expected, &actual));
    }
}

/// `createMock(LoaderInterface::class)` with `exists()` returning
/// `exists`: counts the calls of `exists()` and `getSourceContext()`.
struct MockLoader {
    exists: bool,
    exists_calls: Cell<usize>,
    source_calls: Cell<usize>,
}

impl MockLoader {
    fn new(exists: bool) -> Rc<Self> {
        Rc::new(Self {
            exists,
            exists_calls: Cell::new(0),
            source_calls: Cell::new(0),
        })
    }
}

impl Loader for MockLoader {
    fn class(&self) -> &'static str {
        "MockObject_LoaderInterface"
    }

    fn get_source_context(&self, name: &[u8]) -> Result<Source, Error> {
        self.source_calls.set(self.source_calls.get() + 1);
        Ok(Source::new("", String::from_utf8_lossy(name)))
    }

    fn get_cache_key(&self, _name: &[u8]) -> Result<Vec<u8>, Error> {
        Ok(Vec::new())
    }

    fn is_fresh(&self, _name: &[u8], _time: i64) -> Result<bool, Error> {
        Ok(true)
    }

    fn exists(&self, _name: &[u8]) -> bool {
        self.exists_calls.set(self.exists_calls.get() + 1);
        self.exists
    }
}

#[test]
fn testExists() {
    let loader1 = MockLoader::new(false);
    let loader2 = MockLoader::new(true);

    let loader = ChainLoader::new([]);
    loader.add_loader(Rc::clone(&loader1) as Rc<dyn Loader>);
    loader.add_loader(Rc::clone(&loader2) as Rc<dyn Loader>);

    assert!(loader.exists(b"foo"));

    // expects($this->once())->method('exists'), never() getSourceContext
    assert_eq!(1, loader1.exists_calls.get());
    assert_eq!(0, loader1.source_calls.get());
    assert_eq!(1, loader2.exists_calls.get());
    assert_eq!(0, loader2.source_calls.get());
}

/// Not upstream: the "not defined" message lists the errors of the
/// loaders that have the template but fail, with their class for
/// `getCacheKey()` and `isFresh()` (ChainLoader.php).
#[test]
fn errors_of_failing_loaders_are_listed() {
    struct Failing;
    impl Loader for Failing {
        fn class(&self) -> &'static str {
            "App\\FailingLoader"
        }
        fn get_source_context(&self, _name: &[u8]) -> Result<Source, Error> {
            Err(Error::loader("no source", -1, None))
        }
        fn get_cache_key(&self, _name: &[u8]) -> Result<Vec<u8>, Error> {
            Err(Error::loader("no key", -1, None))
        }
        fn is_fresh(&self, _name: &[u8], _time: i64) -> Result<bool, Error> {
            Err(Error::loader("no time", -1, None))
        }
        fn exists(&self, _name: &[u8]) -> bool {
            true
        }
    }
    let loader = ChainLoader::new([Rc::new(Failing) as Rc<dyn Loader>, Rc::new(Failing)]);

    assert_eq!(
        b"Template \"foo\" is not defined (no source, no source).",
        loader.get_source_context(b"foo").unwrap_err().message()
    );
    assert_eq!(
        b"Template \"foo\" is not defined (App\\FailingLoader: no key, App\\FailingLoader: no key).",
        loader.get_cache_key(b"foo").unwrap_err().message()
    );
    assert_eq!(
        b"Template \"foo\" is not defined (App\\FailingLoader: no time, App\\FailingLoader: no time).",
        loader.is_fresh(b"foo", 0).unwrap_err().message()
    );
}
