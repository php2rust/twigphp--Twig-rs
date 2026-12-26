//! `MarkdownExtension::htmlToMarkdown()` on the HTML a template gives it
//! (fragments, documents) and the options it may pass, against what PHP
//! returned (`data/markdown_extra.json`, "extension"): run in order on one
//! thread, as PHP ran them in one process, since the extension keeps one
//! converter for each options array. [`KNOWN_DIFFERENCES`] lists the
//! inputs whose result differs (docs/differences.md); the list
//! stays exact: each must still differ.
//!
//! Upstream: none

use twig_markdown_extra::runtime::html_to_markdown;

use crate::{array, bytes, data, error_text};

/// The inputs whose result differs: none since the parse is libxml's
/// (compatibility-tools' `dom_html`); `<p><em>x<p>y`, where html5ever built another
/// tree, now matches.
const KNOWN_DIFFERENCES: &[&str] = &[];

#[test]
fn html_to_markdown_vectors() {
    let data = data();
    let records = data["extension"].as_array().unwrap();
    let mut failures = Vec::new();
    for record in records {
        let html = bytes(&record["html"]);
        let expected = record.get("output").map_or_else(
            || String::from_utf8_lossy(&bytes(&record["error"])).into_owned(),
            |o| String::from_utf8_lossy(&bytes(o)).into_owned(),
        );
        let got = match html_to_markdown(&html, &array(&record["options"])) {
            Ok(out) => String::from_utf8_lossy(&out).into_owned(),
            Err(e) => error_text(&e),
        };
        let known = KNOWN_DIFFERENCES.contains(&String::from_utf8_lossy(&html).as_ref());
        if known && got == expected {
            failures.push(format!(
                "{:?} is a known difference but matches",
                String::from_utf8_lossy(&html)
            ));
        } else if !known && got != expected {
            failures.push(format!(
                "{:?} {}\n  expected: {expected:?}\n  got:      {got:?}",
                String::from_utf8_lossy(&html),
                record["options"]
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} differ:\n{}",
        failures.len(),
        records.len(),
        failures.join("\n")
    );
}
