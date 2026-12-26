//! Tests/FunctionalTest.php at twig/markdown-extra 8a8e3c28ed17b03ed4965b2e265a018d61f00ba5.
//! Names and assertions are PHPUnit's. The templates are compiled ahead
//! of time by build.rs (`FUNCTIONAL`). `testMarkdown()` runs the converters
//! this port has: `LeagueMarkdown` and `DefaultMarkdown` (`CommonMark`);
//! `ErusevMarkdown` and `TempestMarkdown` bind PHP libraries that have no
//! Rust port (README.md).
//!
//! Upstream: twig/markdown-extra Tests/FunctionalTest.php

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use twig::EnvironmentOptions;
use twig::loader::CompiledEntry;
use twig_markdown_extra::runtime::{cached_converters, html_to_markdown};
use twig_markdown_extra::{DefaultMarkdown, LeagueMarkdown, MarkdownInterface, MarkdownRuntime};

use crate::environment;
use crate::generated::FUNCTIONAL;

fn set(name: &str) -> &'static [CompiledEntry] {
    FUNCTIONAL
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, t)| *t)
        .unwrap()
}

/// `getMarkdownTests()`: the set and the expected pattern.
const MARKDOWN_TESTS: &[(&str, &str)] = &[
    ("markdown_0", "<h1[^>]*>Hello</h1>\n+<p>Great!\\s*</p>"),
    ("markdown_1", "<h1[^>]*>Hello</h1>\n+<p>Great!\\s*</p>"),
    ("markdown_2", "<h1[^>]*>Hello</h1>\n+<p>Great!\\s*</p>"),
    ("markdown_3", "<p>Paragraph 1</p>\n+<p>Paragraph 2\\s*</p>"),
];

/// `assertMatchesRegularExpression($pattern, $string)`.
fn assert_matches(pattern: &str, string: &[u8]) {
    let regex = Pcre::new(pattern.as_bytes()).unwrap();
    assert!(
        regex.is_match(string).unwrap(),
        "{pattern} does not match {:?}",
        String::from_utf8_lossy(string)
    );
}

const fn trim(s: &[u8]) -> &[u8] {
    s.trim_ascii()
}

#[test]
fn testMarkdown() {
    let classes: [fn() -> Box<dyn MarkdownInterface>; 2] = [
        || Box::new(LeagueMarkdown::new()),
        || Box::new(DefaultMarkdown::new()),
    ];
    for (name, expected) in MARKDOWN_TESTS {
        for class in classes {
            let twig = environment(set(name), EnvironmentOptions::default(), class);
            let output = twig.render(b"index", PhpArray::new()).unwrap();
            assert_matches(&format!("~{expected}~m"), trim(&output));
        }
    }
}

/// `getIndentationTests()`.
const INDENTATION_TESTS: &[(&str, &str, &str)] = &[
    (
        "leading blank line keeps blank lines",
        "\nParagraph 1\n\nParagraph 2",
        "\nParagraph 1\n\nParagraph 2",
    ),
    (
        "common indentation is removed",
        "\n    Hello\n    =====\n\n    Great!\n",
        "\nHello\n=====\n\nGreat!\n",
    ),
    (
        "minimal common indentation is removed",
        "    a\n      b\n",
        "a\n  b\n",
    ),
    (
        "indented code block before non-indented prose is preserved",
        "    Code\n\nParagraph\n",
        "    Code\n\nParagraph\n",
    ),
    (
        "tab indentation is removed",
        "\tHello\n\tGreat!\n",
        "Hello\nGreat!\n",
    ),
    (
        "mixed tabs and spaces are left untouched",
        "\ta\n    b\n",
        "\ta\n    b\n",
    ),
    (
        "blank lines are ignored when computing indentation",
        "    a\n\n    b\n",
        "a\n\nb\n",
    ),
];

/// The test's anonymous converter: the body as it is.
struct Identity;

impl MarkdownInterface for Identity {
    fn convert(&self, body: &[u8]) -> Result<Vec<u8>, twig::Error> {
        Ok(body.to_vec())
    }
}

#[test]
fn testStripsCommonIndentation() {
    for (name, body, expected) in INDENTATION_TESTS {
        let runtime = MarkdownRuntime::new(Box::new(Identity));

        assert_eq!(
            expected.as_bytes(),
            runtime.convert(body.as_bytes()).unwrap(),
            "{name}"
        );
    }
}

#[test]
fn testMarkdownToHtmlIsNotSafeInJsContext() {
    let twig = environment(set("js_context"), EnvironmentOptions::default(), || {
        Box::new(DefaultMarkdown::new())
    });

    let output = twig.render(b"index", PhpArray::new()).unwrap();

    assert!(!output.windows(4).any(|w| w == b"<h1>"));
    assert_matches(
        "{\\\\u003[Cc]h1\\\\u003[Ee]Hello\\\\u003[Cc]\\\\/h1\\\\u003[Ee]}",
        &output,
    );
}

#[test]
fn testHtmlToMarkdownConverterCacheIsBounded() {
    let convert = |i: usize| {
        let mut options = PhpArray::new();
        options.insert("remove_nodes", Value::from(format!("tag{i}").as_str()));
        html_to_markdown(b"<p>foo</p>", &options).unwrap()
    };
    for i in 0..250 {
        convert(i);
    }

    assert_eq!(100, cached_converters());
    assert_eq!(b"foo".to_vec(), convert(249));
}
