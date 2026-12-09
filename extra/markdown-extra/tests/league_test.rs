//! `CommonMarkConverter` against league/commonmark 2.10.3's HTML, recorded
//! by `oracle/recorders/twig_league_commonmark.php` (`scripts/record.sh
//! twig-league-commonmark`): each input converted with no extension (as
//! `LeagueMarkdown` makes its converter) and with `StrikethroughExtension`
//! (as twig/extra-bundle's `IntegrationTest` registers it).
//!
//! Upstream: none

use php_value::{PhpArray, php_array};
use serde_json::Value as Json;
use twig_markdown_extra::league::STRIKETHROUGH_EXTENSION;
use twig_markdown_extra::{CommonMarkConverter, LeagueMarkdown, MarkdownInterface};

use crate::bytes;

#[test]
fn the_converters_give_leagues_html() {
    let data: Json = serde_json::from_str(include_str!("data/league_commonmark.json")).unwrap();
    let mut strikethrough = CommonMarkConverter::new(&PhpArray::new()).unwrap();
    strikethrough
        .add_extension(STRIKETHROUGH_EXTENSION)
        .unwrap();
    let league = LeagueMarkdown::new();

    let cases = data["cases"].as_array().unwrap();
    assert_eq!(19, cases.len());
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
fn an_option_or_another_extension_is_refused() {
    let error = CommonMarkConverter::new(&php_array!["html_input" => "escape"]).unwrap_err();
    assert!(error.to_string().contains("\"html_input\""), "{error}");

    let mut converter = CommonMarkConverter::new(&PhpArray::new()).unwrap();
    let error = converter
        .add_extension("League\\CommonMark\\Extension\\Table\\TableExtension")
        .unwrap_err();
    assert!(error.to_string().contains("TableExtension"), "{error}");
}

#[test]
fn input_that_is_not_utf8_is_leagues_exception() {
    let error = CommonMarkConverter::DEFAULT.convert(b"\xff").unwrap_err();
    assert!(
        error
            .to_string()
            .contains("Unexpected encoding - UTF-8 or ASCII was expected"),
        "{error}"
    );
}
