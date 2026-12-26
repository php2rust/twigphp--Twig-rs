//! `LeagueCommonMarkConverterFactory` (upstream has no test of its own):
//! the converter it makes with `IntegrationTest`'s Kernel's extension
//! (`StrikethroughExtension`, tagged `twig.markdown.league_extension`)
//! gives what `IntegrationTest` asserts for its template's body, through
//! `LeagueMarkdown` and `MarkdownRuntime` as the `markdown_to_html`
//! filter calls them.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use twig_extra_bundle::LeagueCommonMarkConverterFactory;
use twig_markdown_extra::league::STRIKETHROUGH_EXTENSION;
use twig_markdown_extra::{LeagueMarkdown, MarkdownRuntime};

#[test]
fn the_converter_has_the_tagged_extensions() {
    let factory = LeagueCommonMarkConverterFactory::new(
        [STRIKETHROUGH_EXTENSION.to_owned()],
        PhpArray::new(),
    );
    let runtime = MarkdownRuntime::new(Box::new(LeagueMarkdown::with_converter(
        factory.invoke().unwrap(),
    )));

    // Tests/Fixture/views/markdown_to_html.html.twig's body.
    let rendered = runtime.convert(b"\n# Hello ~~World~~\n").unwrap();
    assert!(
        String::from_utf8_lossy(&rendered).contains("<h1>Hello <del>World</del></h1>"),
        "{}",
        String::from_utf8_lossy(&rendered)
    );
}

#[test]
fn without_extensions_it_is_commonmark() {
    let converter = LeagueCommonMarkConverterFactory::new([], PhpArray::new())
        .invoke()
        .unwrap();
    assert_eq!(
        b"<h1>Hello ~~World~~</h1>\n".to_vec(),
        converter.convert(b"# Hello ~~World~~\n").unwrap()
    );
}

#[test]
fn the_configuration_is_used_and_an_unknown_extension_is_refused() {
    let factory = LeagueCommonMarkConverterFactory::new(
        [],
        php_array!["renderer" => php_array!["soft_break" => "<br>"]],
    );
    assert_eq!(
        b"<p>a<br>b</p>\n".to_vec(),
        factory.invoke().unwrap().convert(b"a\nb").unwrap()
    );

    let factory =
        LeagueCommonMarkConverterFactory::new(["App\\Extension".to_owned()], PhpArray::new());
    assert!(factory.invoke().is_err());
}
