//! TokenParser/BlockTokenParserTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689:
//! the two tests that render. The other tests parse only and are in the
//! twig crate. The templates are the `block_docs_*` findings sets, which
//! PHP renders too (`tests/data/findings.json`). Data-provider rows are
//! written out as cases of one test.
//!
//! Upstream: twig/twig tests/TokenParser/BlockTokenParserTest.php

use php2rs_compatibility_tools::value::PhpArray;
use twig::{Autoescape, Environment, EnvironmentOptions, Source};

use crate::findings_test::{environment, sets};

/// `$env->render('index')` in the environment of the findings set `name`.
fn render(name: &str) -> String {
    let set = sets()
        .into_iter()
        .find(|s| s["name"] == name)
        .unwrap_or_else(|| panic!("the {name} set"));
    let twig = environment(&set);
    let output = twig
        .load(b"index")
        .and_then(|t| t.render(&twig, PhpArray::new()))
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    String::from_utf8(output).unwrap()
}

#[test]
fn testDocumentationWhitespaceControl() {
    // provideDocumentationWhitespaceControl()
    let cases = [
        (
            "opening whitespace trim marker",
            "A \n{##- The main content #}\n{% block content %}B{% endblock %}",
            "AB",
        ),
        (
            "opening line whitespace trim marker",
            "A \n  {##~ The main content #}\n{% block content %}B{% endblock %}",
            "A \nB",
        ),
        (
            "closing whitespace trim marker",
            "A{## The main content -##}\n  {% block content %}B{% endblock %}",
            "AB",
        ),
        (
            "closing line whitespace trim marker",
            "A{## The main content ~##}  \n{% block content %}B{% endblock %}",
            "A\nB",
        ),
    ];
    // ['autoescape' => false, 'optimizations' => 0]
    let env = Environment::with_options(
        Vec::new(),
        EnvironmentOptions {
            autoescape: Autoescape::Off,
            optimizations: 0,
            ..EnvironmentOptions::default()
        },
    )
    .unwrap();
    for (i, (case, template, expected_output)) in cases.into_iter().enumerate() {
        let module = env.parse_source(Source::new(template, "index")).unwrap();
        let block = module
            .get_node("blocks")
            .and_then(|b| b.get_node("content"))
            .and_then(|b| b.get_node("0"))
            .unwrap();

        assert_eq!(
            block.documentation().as_deref(),
            Some(&b"The main content"[..]),
            "{case}"
        );
        assert_eq!(
            expected_output,
            render(&format!("block_docs_whitespace_{}", i + 1)),
            "{case}"
        );
    }
}

#[test]
fn testShortcutAssignmentNamedDocsRemainsValid() {
    assert_eq!("The page title", render("block_docs_shortcut"));
}
