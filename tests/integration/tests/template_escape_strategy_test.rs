//! TemplateEscapeStrategyTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689.
//! Names and assertions are PHPUnit's; data-provider rows are written out
//! as cases of one test. The templates are the `escape_strategy_*`
//! findings sets (one for each `autoescape` option), which PHP renders
//! too (`tests/data/findings.json`).
//!
//! `testEmbeddedTemplatesExposeTheStrategyOfTheirTemplate` counts PHP
//! methods in the compiled source; the translation counts the Rust
//! `default_escape_strategy()` methods and their `js` value.
//! `TemplateWithoutStrategy` is a hand-written `CompiledTemplate` that
//! does not define the method.
//!
//! Upstream: twig/twig tests/TemplateEscapeStrategyTest.php

use std::rc::Rc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use twig::loader::{CompiledArrayLoader, CompiledEntry};
use twig::template::{Blocks, CompiledTemplate, Context, Template};
use twig::{Autoescape, Environment, EnvironmentOptions, Error, Source};

use crate::findings_test::{environment, sets};

fn set_environment(name: &str) -> Environment {
    let set = sets()
        .into_iter()
        .find(|s| s["name"] == name)
        .unwrap_or_else(|| panic!("the {name} set"));
    environment(&set)
}

/// `$twig->load($name)->getDefaultEscapeStrategy()`, `None` for `false`.
fn strategy(twig: &Environment, name: &str) -> Option<String> {
    twig.load(name.as_bytes())
        .and_then(|t| t.default_escape_strategy(twig))
        .unwrap()
        .map(|s| String::from_utf8(s.to_vec()).unwrap())
}

#[test]
fn testCompiledTemplatesExposeTheirStrategy() {
    // provideTemplates(): expected, name, the set of its autoescape option
    let cases = [
        (
            Some("html"),
            "guessed_html.html.twig",
            "escape_strategy_name",
        ),
        (Some("js"), "guessed_js.js.twig", "escape_strategy_name"),
        (None, "guessed_none.txt.twig", "escape_strategy_name"),
        (Some("html"), "forced_html.js.twig", "escape_strategy_html"),
        (None, "disabled.html.twig", "escape_strategy_off"),
    ];
    for (expected, name, set) in cases {
        let twig = set_environment(set);

        assert_eq!(expected, strategy(&twig, name).as_deref(), "{name}");
    }
}

#[test]
fn testAnAutoescapeTagDoesNotChangeTheStrategyOfTheTemplate() {
    // provideAutoescapeTags()
    let twig = set_environment("escape_strategy_tags");
    for name in ["another_strategy.html.twig", "no_escaping.html.twig"] {
        assert_eq!(Some("html"), strategy(&twig, name).as_deref(), "{name}");
    }
}

#[test]
fn testTheStrategyDescribesTheBodyAndNotWhatTheTemplateRenders() {
    let twig = set_environment("escape_strategy_inherits");

    let template = twig.load(b"inherits.html.twig").unwrap();

    assert_eq!(
        Some(&b"html"[..]),
        template.default_escape_strategy(&twig).unwrap().as_deref()
    );
    let mut context = PhpArray::new();
    context.insert("value", Value::from("<b>"));
    assert_eq!(b"<b>".as_slice(), template.render(&twig, context).unwrap());
}

#[test]
fn testEmbeddedTemplatesExposeTheStrategyOfTheirTemplate() {
    let twig = set_environment("escape_strategy_embedded");

    let compiled = twig
        .compile_source(Source::new(
            "{% embed 'layout.html.twig' %}{% block content %}{{ value }}{% endblock %}{% endembed %}",
            "index.js.twig",
        ))
        .unwrap();

    assert_eq!(
        2,
        compiled
            .matches("fn default_escape_strategy(&self) -> Option<&'static [u8]>")
            .count()
    );
    assert_eq!(2, compiled.matches("Some(b\"js\")").count());
}

/// `TemplateWithoutStrategy`: a template class that does not define
/// `getDefaultEscapeStrategy()`.
struct TemplateWithoutStrategy;

impl CompiledTemplate for TemplateWithoutStrategy {
    fn template_name(&self) -> &'static [u8] {
        b"index.html.twig"
    }

    fn source_context(&self) -> Source {
        Source::new("", "index.html.twig")
    }

    fn construct(&self, this: &Rc<Template>, _env: &Environment) -> Result<(), Error> {
        this.set_parent(None);
        this.set_blocks(Blocks::new());
        Ok(())
    }

    fn do_display(
        &self,
        _this: &Rc<Template>,
        _env: &Environment,
        _context: Context,
        _blocks: &Blocks,
        _out: &mut Vec<u8>,
    ) -> Result<(), Error> {
        Ok(())
    }

    fn call_block(
        &self,
        _name: &[u8],
        _this: &Rc<Template>,
        _env: &Environment,
        _context: Context,
        _blocks: &Blocks,
        _out: &mut Vec<u8>,
    ) -> Result<(), Error> {
        Ok(())
    }
}

static WITHOUT_STRATEGY: TemplateWithoutStrategy = TemplateWithoutStrategy;
static WITHOUT_STRATEGY_TEMPLATES: [CompiledEntry; 1] =
    [(b"index.html.twig", None, &WITHOUT_STRATEGY, b"")];

#[test]
fn testTemplatesCompiledBeforeTheStrategyWasExposedReportNoStrategy() {
    let twig = Environment::with_options(
        Vec::new(),
        EnvironmentOptions {
            autoescape: Autoescape::Name,
            ..EnvironmentOptions::default()
        },
    )
    .unwrap();
    twig.set_loader(Rc::new(CompiledArrayLoader {
        templates: &WITHOUT_STRATEGY_TEMPLATES,
    }));

    assert_eq!(None, strategy(&twig, "index.html.twig"));
}
