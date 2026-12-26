//! Runtime/EscaperRuntimeTest.php. Names and assertions are PHPUnit's;
//! data-provider rows are written out as cases of one test, and the
//! provider arrays of the test class are constants here. A decimal key
//! of those arrays (`'0'`, `'9'`) is an int in PHP, so the escaper gets
//! an int, which it gives back, and `assertEquals()` compares loosely.
//!
//! Upstream: twig/twig tests/Runtime/EscaperRuntimeTest.php

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Value};
use twig::markup::Markup;
use twig::runtime::escaper::{EscaperRuntime, html};
use twig::{Error, ErrorKind};

/// `Twig\Tests\Runtime\escaper($string, $charset)`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of a custom escaper"
)]
fn escaper(string: &[u8], charset: &[u8]) -> Result<Vec<u8>, Error> {
    Ok([string, b"**", charset].concat())
}

#[test]
fn testCustomEscaper() {
    let cases: [(&str, Value, &str, Option<&[u8]>); 3] = [
        (
            "foo**ISO-8859-1",
            Value::from("foo"),
            "foo",
            Some(b"ISO-8859-1"),
        ),
        ("**ISO-8859-1", Value::Null, "foo", Some(b"ISO-8859-1")),
        ("42**UTF-8", Value::Int(42), "foo", None),
    ];
    for (expected, string, strategy, charset) in cases {
        let mut escaper_runtime = EscaperRuntime::new(b"UTF-8");
        escaper_runtime.set_escaper(b"foo", escaper);
        let escaped = escaper_runtime
            .escape(&string, strategy.as_bytes(), charset, false)
            .unwrap();
        assert_eq!(escaped, Value::from(expected), "{string:?}");
    }
}

/// A key of a provider array as PHP stores it: a decimal-integer string
/// (`'0'`, `'9'`) becomes an int key, so `foreach` gives an int.
fn php_key(key: &str) -> Value {
    match Key::from_bytes(key.as_bytes()) {
        Key::Int(i) => Value::Int(i),
        Key::Str(s) => Value::String(s),
    }
}

/// `assertEquals($value, (new EscaperRuntime())->escape($key, $strategy), 'Failed to escape: '.$key)`
/// for each pair.
fn assert_escapes(pairs: &[(&str, &str)], strategy: &str) {
    for &(key, value) in pairs {
        let key = php_key(key);
        let escaped = EscaperRuntime::new(b"UTF-8")
            .escape(&key, strategy.as_bytes(), None, false)
            .unwrap_or_else(|e| panic!("Failed to escape: {key:?}: {e}"));
        assert!(
            loose_equals(&Value::from(value), &escaped),
            "Failed to escape: {key:?}: {escaped:?}"
        );
    }
}

/// `$htmlSpecialChars`.
const HTML_SPECIAL_CHARS: &[(&str, &str)] = &[
    ("'", "&#039;"),
    ("\"", "&quot;"),
    ("<", "&lt;"),
    (">", "&gt;"),
    ("&", "&amp;"),
];

/// `$htmlAttrSpecialChars`.
const HTML_ATTR_SPECIAL_CHARS: &[(&str, &str)] = &[
    ("'", "&#x27;"),
    // Characters beyond ASCII value 255 to unicode escape
    ("Ā", "&#x0100;"),
    ("😀", "&#x1F600;"),
    // Immune chars excluded
    (",", ","),
    (".", "."),
    ("-", "-"),
    ("_", "_"),
    // Basic alnums excluded
    ("a", "a"),
    ("A", "A"),
    ("z", "z"),
    ("Z", "Z"),
    ("0", "0"),
    ("9", "9"),
    // Basic control characters and null
    ("\r", "&#x0D;"),
    ("\n", "&#x0A;"),
    ("\t", "&#x09;"),
    ("\0", "&#xFFFD;"),
    // Encode chars as named entities where possible
    ("<", "&lt;"),
    (">", "&gt;"),
    ("&", "&amp;"),
    ("\"", "&quot;"),
    // Encode spaces for quoteless attribute protection
    (" ", "&#x20;"),
];

/// `$jsSpecialChars`.
const JS_SPECIAL_CHARS: &[(&str, &str)] = &[
    // HTML special chars - escape without exception to hex
    ("<", "\\u003C"),
    (">", "\\u003E"),
    ("'", "\\u0027"),
    ("\"", "\\u0022"),
    ("&", "\\u0026"),
    ("/", "\\/"),
    // Characters beyond ASCII value 255 to unicode escape
    ("Ā", "\\u0100"),
    ("😀", "\\uD83D\\uDE00"),
    // Immune chars excluded
    (",", ","),
    (".", "."),
    ("_", "_"),
    // Basic alnums excluded
    ("a", "a"),
    ("A", "A"),
    ("z", "z"),
    ("Z", "Z"),
    ("0", "0"),
    ("9", "9"),
    // Basic control characters and null
    ("\r", "\\r"),
    ("\n", "\\n"),
    ("\x08", "\\b"),
    ("\t", "\\t"),
    ("\x0C", "\\f"),
    ("\0", "\\u0000"),
    // Encode spaces for quoteless attribute protection
    (" ", "\\u0020"),
];

/// `$urlSpecialChars`.
const URL_SPECIAL_CHARS: &[(&str, &str)] = &[
    // HTML special chars - escape without exception to percent encoding
    ("<", "%3C"),
    (">", "%3E"),
    ("'", "%27"),
    ("\"", "%22"),
    ("&", "%26"),
    // Characters beyond ASCII value 255 to hex sequence
    ("Ā", "%C4%80"),
    // Punctuation and unreserved check
    (",", "%2C"),
    (".", "."),
    ("_", "_"),
    ("-", "-"),
    (":", "%3A"),
    (";", "%3B"),
    ("!", "%21"),
    // Basic alnums excluded
    ("a", "a"),
    ("A", "A"),
    ("z", "z"),
    ("Z", "Z"),
    ("0", "0"),
    ("9", "9"),
    // Basic control characters and null
    ("\r", "%0D"),
    ("\n", "%0A"),
    ("\t", "%09"),
    ("\0", "%00"),
    // PHP quirks from the past
    (" ", "%20"),
    ("~", "~"),
    ("+", "%2B"),
];

/// `$cssSpecialChars`.
const CSS_SPECIAL_CHARS: &[(&str, &str)] = &[
    // HTML special chars - escape without exception to hex
    ("<", "\\3C "),
    (">", "\\3E "),
    ("'", "\\27 "),
    ("\"", "\\22 "),
    ("&", "\\26 "),
    // Characters beyond ASCII value 255 to unicode escape
    ("Ā", "\\100 "),
    // Immune chars excluded
    (",", "\\2C "),
    (".", "\\2E "),
    ("_", "\\5F "),
    // Basic alnums excluded
    ("a", "a"),
    ("A", "A"),
    ("z", "z"),
    ("Z", "Z"),
    ("0", "0"),
    ("9", "9"),
    // Basic control characters and null
    ("\r", "\\D "),
    ("\n", "\\A "),
    ("\t", "\\9 "),
    ("\0", "\\0 "),
    // Encode spaces for quoteless attribute protection
    (" ", "\\20 "),
];

#[test]
fn testHtmlEscapingConvertsSpecialChars() {
    assert_escapes(HTML_SPECIAL_CHARS, "html");
}

#[test]
fn testHtmlAttributeEscapingConvertsSpecialChars() {
    assert_escapes(HTML_ATTR_SPECIAL_CHARS, "html_attr");
}

#[test]
fn testHtmlAttributeRelaxedEscapingConvertsSpecialChars() {
    assert_escapes(HTML_ATTR_SPECIAL_CHARS, "html_attr_relaxed");
}

#[test]
fn testJavascriptEscapingConvertsSpecialChars() {
    assert_escapes(JS_SPECIAL_CHARS, "js");
}

/// PHP sets `mb_internal_encoding('ISO-8859-1')` first: the escaper must
/// not depend on it. The Rust escaper has no internal encoding to set.
#[test]
fn testJavascriptEscapingConvertsSpecialCharsWithInternalEncoding() {
    assert_escapes(JS_SPECIAL_CHARS, "js");
}

#[test]
fn testJavascriptEscapingReturnsStringIfZeroLength() {
    assert_escapes(&[("", "")], "js");
}

#[test]
fn testJavascriptEscapingReturnsStringIfContainsOnlyDigits() {
    assert_escapes(&[("123", "123")], "js");
}

#[test]
fn testCssEscapingConvertsSpecialChars() {
    assert_escapes(CSS_SPECIAL_CHARS, "css");
}

#[test]
fn testCssEscapingReturnsStringIfZeroLength() {
    assert_escapes(&[("", "")], "css");
}

#[test]
fn testCssEscapingReturnsStringIfContainsOnlyDigits() {
    assert_escapes(&[("123", "123")], "css");
}

#[test]
fn testUrlEscapingConvertsSpecialChars() {
    assert_escapes(URL_SPECIAL_CHARS, "url");
}

/// The test class's `codepointToUtf8()`.
fn codepoint_to_utf8(codepoint: u32) -> Vec<u8> {
    let byte = |b: u32| u8::try_from(b & 0xff).unwrap_or_default();
    if codepoint < 0x80 {
        return vec![byte(codepoint)];
    }
    if codepoint < 0x800 {
        return vec![
            byte(codepoint >> 6 & 0x3f | 0xc0),
            byte(codepoint & 0x3f | 0x80),
        ];
    }
    if codepoint < 0x10000 {
        return vec![
            byte(codepoint >> 12 & 0x0f | 0xe0),
            byte(codepoint >> 6 & 0x3f | 0x80),
            byte(codepoint & 0x3f | 0x80),
        ];
    }
    assert!(
        codepoint < 0x11_0000,
        "Codepoint requested outside of Unicode range."
    );
    vec![
        byte(codepoint >> 18 & 0x07 | 0xf0),
        byte(codepoint >> 12 & 0x3f | 0x80),
        byte(codepoint >> 6 & 0x3f | 0x80),
        byte(codepoint & 0x3f | 0x80),
    ]
}

#[test]
fn testUnicodeCodepointConversionToUtf8() {
    let expected = " ~ޙ";
    let codepoints = [0x20, 0x7e, 0x799];
    let result: Vec<u8> = codepoints.into_iter().flat_map(codepoint_to_utf8).collect();
    assert_eq!(result, expected.as_bytes());
}

/// The OWASP range tests: each code point below 0xFF, as UTF-8, is kept
/// if it is an ASCII letter or digit or in `immune`, and escaped
/// otherwise.
fn assert_owasp_ranges(strategy: &str, immune: &[&str]) {
    for chr in 0..0xff_u32 {
        let literal = Value::String(PhpString::from(codepoint_to_utf8(chr)));
        let escaped = EscaperRuntime::new(b"UTF-8")
            .escape(&literal, strategy.as_bytes(), None, false)
            .unwrap_or_else(|e| panic!("{literal:?}: {e}"));
        let alnum = (0x30..=0x39).contains(&chr)
            || (0x41..=0x5a).contains(&chr)
            || (0x61..=0x7a).contains(&chr);
        let is_immune = immune
            .iter()
            .any(|i| loose_equals(&literal, &Value::from(*i)));
        if alnum || is_immune {
            assert!(loose_equals(&literal, &escaped), "{literal:?}: {escaped:?}");
        } else {
            assert!(
                !loose_equals(&literal, &escaped),
                "{literal:?} should be escaped!"
            );
        }
    }
}

#[test]
fn testJavascriptEscapingEscapesOwaspRecommendedRanges() {
    // Exceptions to escaping ranges
    assert_owasp_ranges("js", &[",", ".", "_"]);
}

#[test]
fn testHtmlAttributeEscapingEscapesOwaspRecommendedRanges() {
    // Exceptions to escaping ranges
    assert_owasp_ranges("html_attr", &[",", ".", "-", "_"]);
}

#[test]
fn testHtmlAttributeRelaxedEscapingEscapesOwaspRecommendedRanges() {
    // Exceptions to escaping ranges
    assert_owasp_ranges(
        "html_attr_relaxed",
        &[",", ".", "-", "_", ":", "@", "[", "]"],
    );
}

#[test]
fn testCssEscapingEscapesOwaspRecommendedRanges() {
    // CSS has no exceptions to escaping ranges
    assert_owasp_ranges("css", &[]);
}

#[test]
fn testUnknownCustomEscaper() {
    let error = EscaperRuntime::new(b"UTF-8")
        .escape(&Value::from("foo"), b"bar", None, false)
        .expect_err("a RuntimeError");
    assert_eq!(error.kind(), ErrorKind::Runtime, "{error}");
}

/// `Extension_TestClass`: implements `Extension_SafeHtmlInterface`, and
/// `__toString()` gives `<br />`.
#[derive(Debug)]
struct ExtensionTestClass;

impl PhpObject for ExtensionTestClass {
    fn class(&self) -> &'static str {
        "Twig\\Tests\\Runtime\\Extension_TestClass"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        matches!(
            class.trim_start_matches('\\'),
            "Twig\\Tests\\Runtime\\Extension_TestClass"
                | "Twig\\Tests\\Runtime\\Extension_SafeHtmlInterface"
        )
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from("<br />"))
    }

    fn is_stringable(&self) -> bool {
        true
    }
}

/// A class and its safe strategies (`setSafeClasses()`).
type SafeClass<'a> = (&'a str, &'a [&'a [u8]]);

#[test]
fn testObjectEscaping() {
    let cases: [(&str, &str, SafeClass<'_>); 4] = [
        (
            "&lt;br /&gt;",
            "<br />",
            ("\\Twig\\Tests\\Runtime\\Extension_TestClass", &[b"js"]),
        ),
        (
            "<br />",
            "\\u003Cbr\\u0020\\/\\u003E",
            ("\\Twig\\Tests\\Runtime\\Extension_TestClass", &[b"html"]),
        ),
        (
            "&lt;br /&gt;",
            "<br />",
            (
                "\\Twig\\Tests\\Runtime\\Extension_SafeHtmlInterface",
                &[b"js"],
            ),
        ),
        (
            "<br />",
            "<br />",
            (
                "\\Twig\\Tests\\Runtime\\Extension_SafeHtmlInterface",
                &[b"all"],
            ),
        ),
    ];
    for (escaped_html, escaped_js, safe_class) in cases {
        let obj = Value::new_object(ExtensionTestClass);
        let mut escaper = EscaperRuntime::new(b"UTF-8");
        escaper.set_safe_classes(&[safe_class]);
        let html = escaper.escape(&obj, b"html", None, true).expect("html");
        let js = escaper.escape(&obj, b"js", None, true).expect("js");
        assert!(
            Value::from(escaped_html).identical(&html),
            "{safe_class:?}: {html:?}"
        );
        assert!(
            Value::from(escaped_js).identical(&js),
            "{safe_class:?}: {js:?}"
        );
    }
}

/// `htmlspecialchars()` of each string is written out.
#[test]
fn testHtmlEscapingLongStringsLikeHtmlspecialchars() {
    // provideLongStrings()
    let padding = "padding ".repeat(5);
    let cases: [(&[u8], &str); 4] = [
        (b"", ""),
        (
            b"<a href=\"#\">Tom & Jerry's</a>",
            "&lt;a href=&quot;#&quot;&gt;Tom &amp; Jerry&#039;s&lt;/a&gt;",
        ),
        ("éàü 😀".as_bytes(), "éàü 😀"),
        (
            b"\xC3\x28 \xFF \xED\xA0\x80 &",
            "\u{FFFD}( \u{FFFD} \u{FFFD} &amp;",
        ),
    ];
    for (string, expected) in cases {
        let string = Value::from(PhpString::from([padding.as_bytes(), string].concat()));
        let escaped = EscaperRuntime::new(b"UTF-8")
            .escape(&string, b"html", None, false)
            .unwrap();
        assert_eq!(
            Value::from(format!("{padding}{expected}").as_str()),
            escaped
        );
    }
}

/// Not upstream: how many U+FFFD `htmlspecialchars()` writes for invalid
/// UTF-8, as PHP 8.4.27 answers.
#[test]
fn invalid_utf8_is_substituted_as_htmlspecialchars_does() {
    let cases: [(&[u8], usize); 14] = [
        (b"\xC0\x80", 2),
        (b"\xF8\x80", 2),
        (b"\xC2\xC0", 1),
        (b"\xDF\xFF", 1),
        (b"\xE0\x80\x80", 1),
        (b"\xED\xA0\x80", 1),
        (b"\xE2\x82\xF5", 1),
        (b"\xE2\xE2\x82", 2),
        (b"\xF0\x80\x80\x80", 1),
        (b"\xF4\x90\x80\x80", 1),
        (b"\xF1\x80\xC1\x80", 1),
        (b"\xF1\x80\xC3\x80", 1),
        (b"\xE2\x82", 1),
        (b"\x80\x80\x80", 3),
    ];
    for (string, substituted) in cases {
        let escaped = html(string);
        assert_eq!(
            substituted,
            String::from_utf8(escaped)
                .unwrap()
                .matches('\u{FFFD}')
                .count(),
            "{string:x?}"
        );
    }
}

/// Not upstream: `js` and `html` in ISO-8859-1, as PHP 8.4.27 answers.
#[test]
fn strings_of_another_charset_are_escaped_in_utf8() {
    let escaper = EscaperRuntime::new(b"ISO-8859-1");
    let string = Value::from(PhpString::from(b"<\xE9>".to_vec()));
    let escape = |strategy: &[u8]| escaper.escape(&string, strategy, None, false).unwrap();

    assert_eq!(Value::from("\\u003C\\u00E9\\u003E"), escape(b"js"));
    assert_eq!(
        Value::from(PhpString::from(b"&lt;\xE9&gt;".to_vec())),
        escape(b"html")
    );
}

#[test]
fn testHtmlAttributeRelaxedEscapingStillEscapesSafeLookingBytesInOtherCharsets() {
    // In UTF-16BE, the bytes of "ab" are the single character U+6162, which must be escaped
    let expected: Vec<u8> = "&#x6162;"
        .encode_utf16()
        .flat_map(u16::to_be_bytes)
        .collect();
    assert_eq!(
        Value::from(PhpString::from(expected)),
        EscaperRuntime::new(b"UTF-16BE")
            .escape(&Value::from("ab"), b"html_attr_relaxed", None, false)
            .unwrap()
    );
}

/// The output of `escape($value, $strategy, null, true)`.
fn autoescaped(escaper: &EscaperRuntime, value: &Value, strategy: &str) -> String {
    escaper
        .escape(value, strategy.as_bytes(), None, true)
        .unwrap()
        .to_php_string_or_stringable()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

#[test]
fn testSafeClassesAreSafeForImpliedStrategies() {
    // provideImpliedStrategies()
    for (escaped, declared_strategy, strategy) in [
        (false, "html_attr", "html"),
        (false, "html_attr", "html_attr_relaxed"),
        (false, "html_attr_relaxed", "html"),
        (true, "html", "html_attr"),
        (true, "html", "html_attr_relaxed"),
        (true, "html_attr_relaxed", "html_attr"),
        (true, "html_attr", "js"),
    ] {
        let mut escaper = EscaperRuntime::new(b"UTF-8");
        escaper.add_safe_class(
            "Twig\\Tests\\Runtime\\Extension_TestClass",
            &[declared_strategy.as_bytes()],
        );

        let output = autoescaped(&escaper, &Value::new_object(ExtensionTestClass), strategy);
        assert_eq!(
            escaped,
            output != "<br />",
            "{declared_strategy} {strategy}"
        );
    }
}

#[test]
fn testInheritedSafeClassesAreSafeForImpliedStrategies() {
    let mut escaper = EscaperRuntime::new(b"UTF-8");
    escaper.add_safe_class(
        "Twig\\Tests\\Runtime\\Extension_SafeHtmlInterface",
        &[b"html_attr"],
    );

    assert_eq!(
        "<br />",
        autoescaped(&escaper, &Value::new_object(ExtensionTestClass), "html")
    );
}

#[test]
fn testMarkupIsOnlySafeForItsOwnStrategies() {
    // provideMarkupSafeStrategies()
    let cases: [(&str, Option<&[&str]>, &str); 7] = [
        ("<br />", None, "js"),
        ("<br />", Some(&["all"]), "js"),
        ("<br />", Some(&["html"]), "html"),
        ("\\u003Cbr\\u0020\\/\\u003E", Some(&["html"]), "js"),
        ("<br />", Some(&["html", "js"]), "js"),
        ("<br />", Some(&["html_attr"]), "html"),
        ("&lt;br /&gt;", Some(&[]), "html"),
    ];
    for (expected, safe_strategies, strategy) in cases {
        let mut markup = Markup::new("<br />", "UTF-8");
        if let Some(strategies) = safe_strategies {
            markup = markup.safe_for(strategies);
        }

        assert_eq!(
            expected,
            autoescaped(
                &EscaperRuntime::new(b"UTF-8"),
                &Value::new_object(markup),
                strategy
            ),
            "{safe_strategies:?} {strategy}"
        );
    }
}

#[test]
fn testMarkupStrategiesTakePrecedenceOverSafeClasses() {
    let mut escaper = EscaperRuntime::new(b"UTF-8");
    escaper.add_safe_class(Markup::CLASS, &[b"html"]);

    let markup = Markup::new("<br />", "UTF-8").safe_for(&["js"]);
    assert_eq!(
        "&lt;br /&gt;",
        autoescaped(&escaper, &Value::new_object(markup), "html")
    );
}

#[test]
fn testMarkupIsEscapedWhenTheDeveloperCallsTheEscapeFilter() {
    let markup = Value::new_object(Markup::new("<br />", "UTF-8").safe_for(&["html"]));
    assert_eq!(
        Value::from("&lt;br /&gt;"),
        EscaperRuntime::new(b"UTF-8")
            .escape(&markup, b"html", None, false)
            .unwrap()
    );
}
