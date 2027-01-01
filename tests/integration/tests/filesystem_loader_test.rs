//! Loader/FilesystemTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689:
//! the tests that render templates a `FilesystemLoader` finds (the others
//! are in php2rs-twigphp-twig's tests). The templates are upstream's fixtures,
//! compiled by the build script as a build step would compile them (the
//! `FILESYSTEM_SETS`); at run time a `CompiledLoader` finds the compiled
//! template of the file the loader resolves a name to. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: twig/twig tests/Loader/FilesystemTest.php

use std::rc::Rc;

use php2rs_compatibility_tools::value::PhpArray;
use twig::loader::{CompiledEntry, CompiledLoader, FilesystemLoader, Loader};
use twig::{Environment, EnvironmentOptions};
use twig_integration::engine;

#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::absolute_paths,
    reason = "build.rs output (compiled Twig templates)"
)]
mod compiled {
    include!(concat!(env!("OUT_DIR"), "/filesystem_sets.rs"));
}

/// twig/twig's `tests/` directory (`__DIR__.'/..'` of a loader test).
pub const TESTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/twig/tests");

/// The compiled templates of the sets `names`.
pub fn compiled(names: &[&str]) -> Vec<CompiledEntry> {
    names
        .iter()
        .flat_map(|name| {
            compiled::FILESYSTEM_SETS
                .iter()
                .find(|(set, _)| set == name)
                .unwrap_or_else(|| panic!("the {name} set"))
                .1
                .iter()
                .copied()
        })
        .collect()
}

/// `new Environment($loader, $options)`: the templates of `sets` (built
/// with these options) as `loader` finds them.
pub fn environment(
    loader: Rc<dyn Loader>,
    sets: &[&str],
    options: EnvironmentOptions,
) -> Environment {
    let twig = Environment::with_options(Vec::new(), options).unwrap();
    engine::set_loader(&twig, Rc::new(CompiledLoader::new(loader, compiled(sets))));
    twig
}

fn render_block(twig: &Environment, name: &str, block: &str) -> String {
    let template = twig.load(name.as_bytes()).unwrap();
    let out = template
        .render_block(twig, block.as_bytes(), PhpArray::new())
        .unwrap();
    String::from_utf8(out).unwrap()
}

#[test]
fn testLoadTemplateAndRenderBlockWithCache() {
    let loader = FilesystemLoader::new(Vec::<String>::new(), None).unwrap();
    loader
        .add_path(
            &format!("{TESTS}/Loader/Fixtures/themes/theme2"),
            "__main__",
        )
        .unwrap();
    loader
        .add_path(
            &format!("{TESTS}/Loader/Fixtures/themes/theme1"),
            "__main__",
        )
        .unwrap();
    loader
        .add_path(
            &format!("{TESTS}/Loader/Fixtures/themes/theme1"),
            "default_theme",
        )
        .unwrap();

    let twig = environment(Rc::new(loader), &["themes"], EnvironmentOptions::default());

    assert_eq!(
        "block from theme 1",
        render_block(&twig, "blocks.html.twig", "b1")
    );

    assert_eq!(
        "block from theme 2",
        render_block(&twig, "blocks.html.twig", "b2")
    );
}

/// `getArrayInheritanceTests()`.
const ARRAY_INHERITANCE_TESTS: &[(&str, &str)] = &[
    (
        "valid array inheritance",
        "array_inheritance_valid_parent.html.twig",
    ),
    (
        "array inheritance with empty first template",
        "array_inheritance_empty_parent.html.twig",
    ),
    (
        "array inheritance with non-existent first template",
        "array_inheritance_nonexistent_parent.html.twig",
    ),
];

#[test]
fn testArrayInheritance() {
    for (row, template_name) in ARRAY_INHERITANCE_TESTS {
        let loader = FilesystemLoader::new(Vec::<String>::new(), None).unwrap();
        loader
            .add_path(&format!("{TESTS}/Loader/Fixtures/inheritance"), "__main__")
            .unwrap();

        let twig = environment(
            Rc::new(loader),
            &["inheritance"],
            EnvironmentOptions::default(),
        );

        assert_eq!(
            "VALID Child",
            render_block(&twig, template_name, "body"),
            "{row}"
        );
    }
}
