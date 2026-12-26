//! NodeVisitor/EscaperTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689.
//! Names and assertions are PHPUnit's; data-provider rows are written out
//! as cases of one test. The templates are the `escaper_fetch_*` and
//! `late_escape` findings sets, which PHP renders too
//! (`tests/data/findings.json`).
//!
//! `testTemplatesFetchTheEscaperOnlyWhenTheyEscape` counts the PHP
//! templates classes that keep an `EscaperRuntime` property. A Rust
//! template calls the escaper runtime where it escapes, so the
//! translation checks that the compiled Rust code calls it when PHP's
//! has the property, and not otherwise.
//!
//! The visitor of `testEscapeFilterAddedByALaterVisitorStillEscapes` is
//! in [`twig_integration::findings_extension`]; it applies to templates
//! whose name starts with `late_escape`.
//!
//! Upstream: twig/twig tests/NodeVisitor/EscaperTest.php

use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use twig::Source;
use twig::compiler::core_callable;

use crate::findings_test::{environment, sets};

fn set_environment(name: &str) -> twig::Environment {
    let set = sets()
        .into_iter()
        .find(|s| s["name"] == name)
        .unwrap_or_else(|| panic!("the {name} set"));
    environment(&set)
}

#[test]
fn testTemplatesFetchTheEscaperOnlyWhenTheyEscape() {
    // provideTemplates(): autoescape, template, escaper classes, expected
    let cases = [
        ("autoescaped print", "{{ foo }}", 1, "&lt;br&gt;"),
        ("print marked as safe", "{{ foo|raw }}", 0, "<br>"),
        (
            "autoescaping disabled",
            "{{ foo }}{# not autoescaped #}",
            0,
            "<br>",
        ),
        ("explicit escape filter", "{{ foo|e }}", 1, "&lt;br&gt;"),
        (
            "autoescape tag",
            "{% autoescape \"html\" %}{{ foo }}{% endautoescape %}",
            1,
            "&lt;br&gt;",
        ),
        (
            "escaping in an embedded template only",
            "{% embed \"embedded\" %}{% block content %}{{ foo|e }}{% endblock %}{% endembed %}",
            1,
            "&lt;br&gt;",
        ),
        (
            "autoescape tag around an embed tag",
            "{% autoescape \"html\" %}{% embed \"embedded\" %}{% block content %}{{ foo }}{% endblock %}{% endembed %}{% endautoescape %}",
            1,
            "&lt;br&gt;",
        ),
    ];
    let escaper = core_callable(r"Twig\Runtime\EscaperRuntime::escape")
        .expect("the escaper is a core callable")
        .0;
    for (i, (case, template, escaper_classes, expected)) in cases.into_iter().enumerate() {
        let env = set_environment(&format!("escaper_fetch_{}", i + 1));

        let code = env.compile_source(Source::new(template, "index")).unwrap();
        assert_eq!(
            escaper_classes > 0,
            code.contains(escaper),
            "{case}: the compiled code calls the escaper"
        );
        let mut context = PhpArray::new();
        context.insert("foo", Value::from("<br>"));
        let output = env
            .load(b"index")
            .and_then(|t| t.render(&env, context))
            .unwrap();
        assert_eq!(expected.as_bytes(), output, "{case}");
    }
}

#[test]
fn testEscapeFilterAddedByALaterVisitorStillEscapes() {
    let env = set_environment("late_escape");

    let output = env
        .load(b"late_escape_index")
        .and_then(|t| t.render(&env, PhpArray::new()))
        .unwrap();
    assert_eq!(b"&lt;br&gt;".as_slice(), output);
}

/// The object of Extension/EscaperTest.php's
/// `testNullCoalescingUsesTheValueItChecked`: `getName()` gives its name
/// once, then `null`.
#[derive(Debug, Default)]
struct NameOnce(AtomicBool);

impl PhpObject for NameOnce {
    fn class(&self) -> &'static str {
        "class@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["getName".to_owned()]
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("getName").then(|| {
            Ok(if self.0.swap(true, Ordering::Relaxed) {
                Value::Null
            } else {
                Value::from("<name>")
            })
        })
    }
}

/// Upstream: twig/twig tests/Extension/EscaperTest.php
#[test]
fn testNullCoalescingUsesTheValueItChecked() {
    // provideNullCoalescingEscaperCases()
    for (strategy, escaped_value, escaped_fallback) in [
        ("html", "&lt;name&gt;", "&lt;fallback&gt;"),
        ("custom", "[<name>]", "[<fallback>]"),
    ] {
        let env = set_environment(&format!("escaper_coalescing_{strategy}"));
        env.escaper_mut().set_escaper(b"custom", |value, _| {
            Ok([b"[".as_slice(), value, b"]"].concat())
        });
        let render = |item: Option<&Value>| {
            let mut context = PhpArray::new();
            if let Some(item) = item {
                context.insert("item", item.clone());
            }
            context.insert("fallback", Value::from("<fallback>"));
            String::from_utf8(env.render(b"index", context).unwrap()).unwrap()
        };
        let item = Value::new_object(NameOnce::default());

        assert_eq!(render(Some(&item)), escaped_value);
        assert_eq!(render(Some(&item)), escaped_fallback);
        assert_eq!(render(None), escaped_fallback);
    }
}
