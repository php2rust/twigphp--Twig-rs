//! Loader/FilesystemTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689.
//! Names and assertions are PHPUnit's. The fixtures are upstream's, in
//! `tests/data/twig/` (the package directory: `__DIR__` is
//! `tests/data/twig/tests/Loader`). PHPUnit runs from the package
//! directory and Cargo from this crate's, so where upstream relies on
//! `getcwd()` the expected cache key starts with `tests/data/twig/`, and
//! the rows that pass `getcwd()` pass the package directory.
//!
//! Upstream: twig/twig tests/Loader/FilesystemTest.php

use std::env;
use std::path::{MAIN_SEPARATOR, PathBuf};

use twig::loader::{FileSystem, FilesystemLoader, Loader, MAIN_NAMESPACE};
use twig::{Error, ErrorKind};

/// The upstream package directory (PHPUnit's `getcwd()`).
const PACKAGE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/twig");
/// `__DIR__` of tests/Loader/FilesystemTest.php.
const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/twig/tests/Loader");

fn realpath(path: &[u8]) -> PathBuf {
    dunce::canonicalize(String::from_utf8_lossy(path).as_ref()).unwrap()
}

#[test]
fn testGetSourceContext() {
    let path = format!("{DIR}/../Fixtures");
    let loader = FilesystemLoader::new([path.clone()], None).unwrap();
    let source = loader.get_source_context(b"errors/index.html").unwrap();
    assert_eq!("errors/index.html", source.name());
    assert_eq!(
        realpath(format!("{path}/errors/index.html").as_bytes()),
        realpath(source.path())
    );
}

/// `getSecurityTests()`.
const SECURITY_TESTS: &[&[u8]] = &[
    b"AutoloaderTest\0.php",
    b"..\\AutoloaderTest.php",
    b"..\\\\\\AutoloaderTest.php",
    b"../AutoloaderTest.php",
    b"..////AutoloaderTest.php",
    b"./../AutoloaderTest.php",
    b".\\..\\AutoloaderTest.php",
    b"././././././../AutoloaderTest.php",
    b".\\./.\\./.\\./../AutoloaderTest.php",
    b"foo/../../AutoloaderTest.php",
    b"foo\\..\\..\\AutoloaderTest.php",
    b"foo/../bar/../../AutoloaderTest.php",
    b"foo/bar/../../../AutoloaderTest.php",
    b"filters/../../AutoloaderTest.php",
    b"filters//..//..//AutoloaderTest.php",
    b"filters\\..\\..\\AutoloaderTest.php",
    b"filters\\\\..\\\\..\\\\AutoloaderTest.php",
    b"filters\\//../\\/\\..\\AutoloaderTest.php",
    b"/../AutoloaderTest.php",
    b"@__main__/../AutoloaderTest.php",
    b"@foo/../AutoloaderTest.php",
    b"@__main__/../../AutoloaderTest.php",
    b"@foo/../../AutoloaderTest.php",
];

#[test]
fn testSecurity() {
    for template in SECURITY_TESTS {
        let fixtures = format!("{DIR}/../Fixtures");
        let loader = FilesystemLoader::new([fixtures.clone()], None).unwrap();
        loader.add_path(&fixtures, "foo").unwrap();

        let e = loader.get_cache_key(template).unwrap_err();
        assert_eq!(ErrorKind::Loader, e.kind(), "{template:?}");
        assert!(
            !String::from_utf8_lossy(e.message()).contains("Unable to find template"),
            "{template:?}: {}",
            String::from_utf8_lossy(e.message())
        );
    }
}

/// `getBasePaths()`: base path, cache key, root path.
fn base_paths() -> Vec<(String, String, Option<String>)> {
    vec![
        (
            format!("{DIR}/Fixtures"),
            "tests/data/twig/tests/Loader/Fixtures/named_quater/named_absolute.html".to_owned(),
            None,
        ),
        (
            format!("{DIR}/Fixtures/../Fixtures"),
            "tests/data/twig/tests/Loader/Fixtures/named_quater/named_absolute.html".to_owned(),
            None,
        ),
        (
            "tests/Loader/Fixtures".to_owned(),
            "tests/Loader/Fixtures/named_quater/named_absolute.html".to_owned(),
            Some(PACKAGE.to_owned()),
        ),
        (
            "Fixtures".to_owned(),
            "Fixtures/named_quater/named_absolute.html".to_owned(),
            Some(format!("{PACKAGE}/tests/Loader")),
        ),
        (
            "Fixtures".to_owned(),
            "Fixtures/named_quater/named_absolute.html".to_owned(),
            Some(format!("{PACKAGE}/tests/../tests/Loader")),
        ),
    ]
}

#[test]
fn testPaths() {
    assert_eq!(
        dunce::canonicalize(env!("CARGO_MANIFEST_DIR")).unwrap(),
        dunce::canonicalize(env::current_dir().unwrap()).unwrap(),
        "Cargo runs the tests from the crate directory"
    );
    for (base_path, cache_key, root_path) in base_paths() {
        let loader = FilesystemLoader::new(
            [
                format!("{base_path}/normal"),
                format!("{base_path}/normal_bis"),
            ],
            root_path.as_deref(),
        )
        .unwrap();
        loader
            .set_paths(
                [
                    format!("{base_path}/named"),
                    format!("{base_path}/named_bis"),
                ],
                "named",
            )
            .unwrap();
        loader
            .add_path(&format!("{base_path}/named_ter"), "named")
            .unwrap();
        loader
            .add_path(&format!("{base_path}/normal_ter"), MAIN_NAMESPACE)
            .unwrap();
        loader
            .prepend_path(&format!("{base_path}/normal_final"), MAIN_NAMESPACE)
            .unwrap();
        loader
            .prepend_path(&format!("{base_path}/named/../named_quater"), "named")
            .unwrap();
        loader
            .prepend_path(&format!("{base_path}/named_final"), "named")
            .unwrap();

        assert_eq!(
            [
                format!("{base_path}/normal_final"),
                format!("{base_path}/normal"),
                format!("{base_path}/normal_bis"),
                format!("{base_path}/normal_ter"),
            ]
            .as_slice(),
            loader.paths(MAIN_NAMESPACE)
        );
        assert_eq!(
            [
                format!("{base_path}/named_final"),
                format!("{base_path}/named/../named_quater"),
                format!("{base_path}/named"),
                format!("{base_path}/named_bis"),
                format!("{base_path}/named_ter"),
            ]
            .as_slice(),
            loader.paths("named")
        );

        // do not use realpath here as it would make the test unuseful
        let key = loader.get_cache_key(b"@named/named_absolute.html").unwrap();
        assert_eq!(
            cache_key,
            String::from_utf8_lossy(&key).replace('\\', "/"),
            "{base_path}"
        );
        assert_eq!(
            b"path (final)\n",
            loader.get_source_context(b"index.html").unwrap().code()
        );
        assert_eq!(
            b"path (final)\n",
            loader
                .get_source_context(b"@__main__/index.html")
                .unwrap()
                .code()
        );
        assert_eq!(
            b"named path (final)\n",
            loader
                .get_source_context(b"@named/index.html")
                .unwrap()
                .code()
        );
    }
}

#[test]
fn testEmptyConstructor() {
    let loader = FilesystemLoader::new(Vec::<String>::new(), None).unwrap();
    assert_eq!(Vec::<String>::new(), loader.paths(MAIN_NAMESPACE));
}

#[test]
fn testGetNamespaces() {
    let temp = env::temp_dir().into_os_string().into_string().unwrap();
    let loader = FilesystemLoader::new([temp.clone()], None).unwrap();
    assert_eq!(vec![MAIN_NAMESPACE], loader.namespaces());

    loader.add_path(&temp, "named").unwrap();
    assert_eq!(vec![MAIN_NAMESPACE, "named"], loader.namespaces());
}

#[test]
fn testFindTemplateExceptionNamespace() {
    let base_path = format!("{DIR}/Fixtures");

    let loader = FilesystemLoader::new([format!("{base_path}/normal")], None).unwrap();
    loader
        .add_path(&format!("{base_path}/named"), "named")
        .unwrap();

    let e = loader
        .get_source_context(b"@named/nowhere.html")
        .unwrap_err();
    assert_eq!(ErrorKind::Loader, e.kind());
    assert!(
        String::from_utf8_lossy(e.message())
            .contains("Unable to find template \"@named/nowhere.html\"")
    );
}

#[test]
fn testFindTemplateWithCache() {
    let base_path = format!("{DIR}/Fixtures");

    let loader = FilesystemLoader::new([format!("{base_path}/normal")], None).unwrap();
    loader
        .add_path(&format!("{base_path}/named"), "named")
        .unwrap();

    // prime the cache for index.html in the named namespace
    let named_source = loader.get_source_context(b"@named/index.html").unwrap();
    assert_eq!(b"named path\n", named_source.code());

    // get index.html from the main namespace
    assert_eq!(
        b"path\n",
        loader.get_source_context(b"index.html").unwrap().code()
    );
}

#[test]
fn testTemplateExistsAlwaysReturnsBool() {
    let loader = FilesystemLoader::new(Vec::<String>::new(), None).unwrap();
    assert!(!loader.exists(b"foo\0.twig"));
    assert!(!loader.exists(b"../foo.twig"));
    assert!(!loader.exists(b"@foo"));
    assert!(!loader.exists(b"foo"));
    assert!(!loader.exists(b"@foo/bar.twig"));

    loader
        .add_path(&format!("{DIR}/Fixtures/normal"), MAIN_NAMESPACE)
        .unwrap();
    assert!(loader.exists(b"index.html"));
    loader
        .add_path(&format!("{DIR}/Fixtures/normal"), "foo")
        .unwrap();
    assert!(loader.exists(b"@foo/index.html"));
}

#[test]
fn testGetSourceContextNormalizesName() {
    // getNamesToNormalize()
    let cases: [(&str, &[u8]); 13] = [
        ("errors/index.html", b"errors\\index.html"),
        ("errors/index.html", b"errors//index.html"),
        ("errors/index.html", b"/errors/index.html"),
        ("errors/index.html", b"./errors/index.html"),
        ("errors/index.html", b"errors/./index.html"),
        ("errors/index.html", b"filters/../errors/index.html"),
        ("errors/index.html", b"filters/./..//errors/index.html"),
        ("errors/index.html", b"@__main__/errors/index.html"),
        ("errors/index.html", b"@__main__/./errors/index.html"),
        ("@foo/errors/index.html", b"@foo/errors/index.html"),
        ("@foo/errors/index.html", b"@foo//errors/index.html"),
        ("@foo/errors/index.html", b"@foo/./errors/index.html"),
        (
            "@foo/errors/index.html",
            b"@foo/filters/../errors/index.html",
        ),
    ];
    let fixtures = format!("{DIR}/../Fixtures");
    for (expected, name) in cases {
        let loader = FilesystemLoader::new([fixtures.clone()], None).unwrap();
        loader.add_path(&fixtures, "foo").unwrap();

        assert_eq!(expected, loader.get_source_context(name).unwrap().name());
    }
}

#[test]
fn testNormalizingANameKeepsItsNamespace() {
    let loader = FilesystemLoader::new([format!("{DIR}/Fixtures/normal")], None).unwrap();
    loader
        .add_path(&format!("{DIR}/Fixtures/named"), "named")
        .unwrap();

    assert!(loader.exists(b"@named/index.html"));
    assert!(!loader.exists(b"/@named/index.html"));
    assert!(!loader.exists(b"./@named/index.html"));
    assert!(!loader.exists(b"@__main__/@named/index.html"));
}

/// The message of the `LoaderError` for a name.
fn error_message<F: FileSystem>(loader: &FilesystemLoader<F>, name: &[u8]) -> String {
    let e = loader.get_source_context(name).unwrap_err();
    assert_eq!(ErrorKind::Loader, e.kind());
    String::from_utf8_lossy(e.message()).into_owned()
}

#[test]
fn testErrorMessagesUseTheNameAsPassed() {
    // getNamesInErrorMessages()
    let cases: [(&str, &[u8]); 5] = [
        (
            r#"Unable to find template "errors\missing.html""#,
            br"errors\missing.html",
        ),
        (
            r#"Unable to find template "/errors/missing.html""#,
            b"/errors/missing.html",
        ),
        (
            r#"Unable to find template "./errors/missing.html""#,
            b"./errors/missing.html",
        ),
        (
            r#"Unable to find template "@__main__/errors/missing.html""#,
            b"@__main__/errors/missing.html",
        ),
        (
            "outside configured directories (errors/../../../etc/passwd)",
            b"errors/../../../etc/passwd",
        ),
    ];
    for (expected, name) in cases {
        let loader = FilesystemLoader::new([format!("{DIR}/../Fixtures")], None).unwrap();
        let message = error_message(&loader, name);
        assert!(message.contains(expected), "{message}");
    }
}

#[test]
fn testErrorMessagesDoNotDependOnTheSpellingThatFailedFirst() {
    let loader = FilesystemLoader::new([format!("{DIR}/../Fixtures")], None).unwrap();
    error_message(&loader, br"errors\missing.html");

    let message = error_message(&loader, b"errors/missing.html");
    assert!(
        message.contains(r#"Unable to find template "errors/missing.html""#),
        "{message}"
    );
}

#[test]
fn testGetCacheKeyFollowsPathsPrependedAfterItWasComputed() {
    let base_path = format!("{DIR}/Fixtures");
    let loader = FilesystemLoader::new([format!("{base_path}/normal")], Some(&base_path)).unwrap();
    let key = || {
        String::from_utf8(loader.get_cache_key(b"index.html").unwrap())
            .unwrap()
            .replace('\\', "/")
    };

    assert_eq!("normal/index.html", key());

    loader
        .prepend_path(&format!("{base_path}/normal_final"), MAIN_NAMESPACE)
        .unwrap();
    assert_eq!("normal_final/index.html", key());
}

/// A file system where every file exists.
struct EveryFile;

impl FileSystem for EveryFile {
    fn is_dir(&self, _path: &str) -> bool {
        true
    }

    fn is_file(&self, _path: &str) -> bool {
        true
    }

    fn realpath(&self, path: &str) -> Option<String> {
        Some(path.to_owned())
    }

    fn read(&self, path: &str) -> Result<Vec<u8>, Error> {
        Ok(path.as_bytes().to_vec())
    }

    fn modified(&self, _path: &str) -> Option<i64> {
        None
    }

    fn current_dir(&self) -> String {
        "/cwd".to_owned()
    }
}

/// PHPUnit counts the calls of `findTemplate()`, a method that cannot be
/// replaced here: the test checks the keys only.
#[test]
fn testGetCacheKeyStopsCachingNewNamesWhenFull() {
    let limit = 10_000;
    let loader = FilesystemLoader::with_file_system(EveryFile, ["/t"], None).unwrap();
    let assert_key = |name: &str| {
        assert_eq!(
            format!("/t/{name}").into_bytes(),
            loader.get_cache_key(name.as_bytes()).unwrap()
        );
    };

    for i in 0..limit {
        assert_key(&format!("template-{i}.html"));
    }

    assert_key("uncached.html");
    assert_key("uncached.html");
    assert_key("template-0.html");
    assert_key(&format!("template-{}.html", limit - 1));
}

/// The rows with `true` as the third argument are the same method here:
/// `false` is `add_unchecked_path()` and `prepend_unchecked_path()`.
#[test]
fn testAddingAPathThatIsNotADirectoryThrows() {
    // getPathsThatAreNotDirectories()
    for method in [FilesystemLoader::add_path, FilesystemLoader::prepend_path] {
        for path in ["Fixtures/missing", "Fixtures/normal/index.html"] {
            let loader = FilesystemLoader::new(Vec::<String>::new(), Some(DIR)).unwrap();

            let e = method(&loader, path, "named").unwrap_err();
            assert_eq!(
                format!(
                    "The \"{path}\" directory does not exist (\"{}{MAIN_SEPARATOR}{path}\").",
                    realpath(DIR.as_bytes()).display()
                ),
                String::from_utf8_lossy(e.message())
            );
            assert_eq!(0, loader.paths("named").len());
        }
    }
}

/// `getPathMethods()`, with `false` as the third argument.
const PATH_METHODS: [fn(&FilesystemLoader, &str, &str); 2] = [
    FilesystemLoader::add_unchecked_path,
    FilesystemLoader::prepend_unchecked_path,
];

#[test]
fn testAddingAPathWithoutCheckingItAcceptsAMissingDirectory() {
    let expected = [
        ["Fixtures/named", "Fixtures/missing"],
        ["Fixtures/missing", "Fixtures/named"],
    ];
    for (method, expected) in PATH_METHODS.into_iter().zip(expected) {
        let loader = FilesystemLoader::new(Vec::<String>::new(), Some(DIR)).unwrap();
        loader.add_unchecked_path("Fixtures/named", "named");
        method(&loader, "Fixtures/missing/", "named");

        assert_eq!(expected.as_slice(), loader.paths("named"));
        assert_eq!(
            b"named path\n",
            loader
                .get_source_context(b"@named/index.html")
                .unwrap()
                .code()
        );

        assert_eq!(
            format!(
                "Unable to find template \"@named/nowhere.html\" (looked into: {}).",
                expected.join(", ")
            ),
            error_message(&loader, b"@named/nowhere.html")
        );
    }
}

#[test]
fn testAddingAPathWithoutCheckingItInvalidatesTheCache() {
    for method in PATH_METHODS {
        let loader = FilesystemLoader::new(Vec::<String>::new(), Some(DIR)).unwrap();
        loader.add_path("Fixtures/normal", "named").unwrap();
        assert!(!loader.exists(b"@named/named_absolute.html"));

        method(&loader, "Fixtures/named_quater", "named");

        assert_eq!(
            b"named path (quater)\n",
            loader
                .get_source_context(b"@named/named_absolute.html")
                .unwrap()
                .code()
        );
    }
}

/// Not upstream: the messages of `FilesystemLoader.php`, which the
/// tests above only check in part.
#[test]
fn error_messages_are_upstreams() {
    let message = |loader: &FilesystemLoader, name: &[u8]| {
        String::from_utf8_lossy(loader.get_source_context(name).unwrap_err().message()).into_owned()
    };
    let normal = format!("{DIR}/Fixtures/normal");
    let loader = FilesystemLoader::new([normal.clone()], None).unwrap();

    assert_eq!(
        "A template name cannot contain NUL bytes.",
        message(&loader, b"a\0b")
    );
    assert_eq!(
        "Looks like you try to load a template outside configured directories (//a\\..//../b).",
        message(&loader, b"//a\\..//../b")
    );
    assert_eq!(
        "Malformed namespaced template name \"@foo\" (expecting \"@namespace/template_name\").",
        message(&loader, b"@foo")
    );
    assert_eq!(
        "There are no registered paths for namespace \"foo\".",
        message(&loader, b"@foo/a")
    );
    assert_eq!(
        format!("Unable to find template \"a\\\\b.html\" (looked into: {normal})."),
        message(&loader, b"a\\\\b.html")
    );
    // the error names the template as it was asked for
    assert_eq!(
        format!("Unable to find template \"a/b.html\" (looked into: {normal})."),
        message(&loader, b"a/b.html")
    );

    let e = loader
        .add_path("does/not/exist", MAIN_NAMESPACE)
        .unwrap_err();
    assert_eq!(ErrorKind::Loader, e.kind());
    let root = env::current_dir()
        .unwrap()
        .into_os_string()
        .into_string()
        .unwrap();
    assert_eq!(
        format!(
            "The \"does/not/exist\" directory does not exist (\"{root}{MAIN_SEPARATOR}does/not/exist\")."
        ),
        String::from_utf8_lossy(e.message())
    );

    // a trailing slash is not kept
    loader.set_paths([format!("{normal}//")], "slash").unwrap();
    assert_eq!([normal].as_slice(), loader.paths("slash"));
}
