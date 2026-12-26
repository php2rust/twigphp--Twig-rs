//! `CommonMarkConverter` against league/commonmark 2.10.3's HTML, recorded
//! by `oracle/recorders/twig_league_commonmark.php` (`scripts/record.sh
//! twig-league-commonmark`): each input converted with no extension (as
//! `LeagueMarkdown` makes its converter) and with `StrikethroughExtension`
//! (as twig/extra-bundle's `IntegrationTest` registers it).
//!
//! Upstream: none

use php2rs_compatibility_tools::value::php_array;
use serde_json::Value as Json;
use twig_markdown_extra::league::STRIKETHROUGH_EXTENSION;
use twig_markdown_extra::{CommonMarkConverter, LeagueMarkdown, MarkdownInterface};

use crate::bytes;

#[test]
fn the_converters_give_leagues_html() {
    let data: Json = serde_json::from_str(include_str!("data/league_commonmark.json")).unwrap();
    let mut strikethrough = CommonMarkConverter::default();
    strikethrough
        .add_extension(STRIKETHROUGH_EXTENSION)
        .unwrap();
    let league = LeagueMarkdown::new();

    let cases = data["cases"].as_array().unwrap();
    assert_eq!(54, cases.len());
    for case in cases {
        let input = bytes(&case["input"]);
        let shown = String::from_utf8_lossy(&input);
        assert_eq!(
            String::from_utf8_lossy(&bytes(&case["default"])),
            String::from_utf8_lossy(&league.convert(&input).unwrap()),
            "default: {shown:?}"
        );
        assert_eq!(
            String::from_utf8_lossy(&bytes(&case["strikethrough"])),
            String::from_utf8_lossy(&strikethrough.convert(&input).unwrap()),
            "strikethrough: {shown:?}"
        );
    }
}

#[test]
fn an_option_and_an_extension() {
    let mut converter = CommonMarkConverter::new(php_array!["html_input" => "escape"]);
    converter
        .add_extension("League\\CommonMark\\Extension\\Autolink\\AutolinkExtension")
        .unwrap();

    assert_eq!(
        "<p>&lt;b&gt; <a href=\"https://example.com\">https://example.com</a></p>\n",
        String::from_utf8(converter.convert(b"<b> https://example.com").unwrap()).unwrap()
    );
}

#[test]
fn a_wrong_option_and_an_unknown_extension() {
    let converter = CommonMarkConverter::new(php_array!["html_input" => "bogus"]);
    let error = converter.convert(b"<b>").unwrap_err();
    assert_eq!(
        "League\\Config\\Exception\\ValidationException",
        error.class()
    );

    let error = CommonMarkConverter::default()
        .add_extension("App\\Extension")
        .unwrap_err();
    assert!(error.to_string().contains("App\\Extension"), "{error}");
}

#[test]
fn input_that_is_not_utf8_is_leagues_exception() {
    let error = CommonMarkConverter::default().convert(b"\xff").unwrap_err();
    assert!(
        error
            .to_string()
            .contains("Unexpected encoding - UTF-8 or ASCII was expected"),
        "{error}"
    );
}
