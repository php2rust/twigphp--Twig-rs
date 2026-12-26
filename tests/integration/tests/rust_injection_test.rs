//! Rust-specific code-injection payloads (T006). Upstream's injection
//! tests (`SandboxTest`, `ModuleNodeTest`, ...) carry PHP payloads; these carry
//! payloads aimed at the generated Rust: quotes and backslashes that would
//! end a string literal, raw-string terminators (`"#`), braces that would
//! close a function, comments, `\x00` and `\u{0}` escapes, and `panic!()`
//! calls. They sit in text, string literals, hash keys, attribute names
//! and the template names of `include()`, `import`, `use`, `embed` and
//! `block()`. Each template of the `rust_injection` set renders as PHP
//! renders it (recorded), and its generated Rust holds no payload outside
//! an escaped literal.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::PhpArray;

use crate::findings_test::{environment, recorded, sets};

fn set() -> serde_json::Value {
    sets()
        .into_iter()
        .find(|s| s["name"] == "rust_injection")
        .expect("the rust_injection set")
}

#[test]
fn rust_payloads_render_as_in_php() {
    let set = set();
    let twig = environment(&set);
    let expected = &recorded()["renders"]["rust_injection"];
    for name in set["templates"].as_object().expect("templates").keys() {
        let output = twig
            .render(name.as_bytes(), PhpArray::new())
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(
            String::from_utf8(output).unwrap(),
            expected[name].as_str().expect("a recorded render"),
            "{name}"
        );
    }
}

/// The generated Rust without its string literals (`"..."`, `b"..."`),
/// whose escapes are skipped.
fn outside_literals(code: &str) -> String {
    let mut out = String::new();
    let mut chars = code.chars();
    while let Some(c) = chars.next() {
        if c != '"' {
            out.push(c);
            continue;
        }
        while let Some(c) = chars.next() {
            match c {
                '\\' => {
                    chars.next();
                }
                '"' => break,
                _ => {}
            }
        }
        out.push_str("\"\"");
    }
    out
}

#[test]
fn rust_payloads_stay_inside_literals() {
    let set = set();
    let twig = environment(&set);
    for (name, template) in set["templates"].as_object().expect("templates") {
        let compiled = twig
            .compile_source(twig::Source::new(template.as_str().unwrap(), name))
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        // each module (the template and its embedded ones) starts with a
        // `/* name */` header: Rust block comments nest, so it holds no
        // other `/*` or `*/`
        let mut body = String::new();
        for line in compiled.lines() {
            if line.starts_with("/* ") {
                assert_eq!(line.matches("/*").count(), 1, "{line}");
                assert_eq!(line.matches("*/").count(), 1, "{line}");
                assert!(line.ends_with(" */"), "{line}");
            } else {
                body.push_str(line);
                body.push('\n');
            }
        }
        let code = outside_literals(&body);
        for payload in ["panic!", "fn x", "r#", "/*", "*/"] {
            assert!(
                !code.contains(payload),
                "{name}: {payload} outside a literal in {compiled}"
            );
        }
    }
}
