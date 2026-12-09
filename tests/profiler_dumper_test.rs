//! TextTest.php, HtmlTest.php and BlackfireTest.php at twig/twig
//! 8c737079b726af72ff8ef3c595be9f6a810ea1ef, with `ProfilerTestCase`'s
//! profile. Names and assertions are PHPUnit's;
//! `assertStringMatchesFormat()` is [`assert_matches_format`] (`%d`, `%s`
//! and `%%`, the placeholders the tests use).
//!
//! Upstream: twig/twig tests/Profiler/Dumper/ProfilerTestCase.php tests/Profiler/Dumper/TextTest.php tests/Profiler/Dumper/HtmlTest.php tests/Profiler/Dumper/BlackfireTest.php

use std::rc::Rc;

use twig::profiler::dumper::{BaseDumper, BlackfireDumper, HtmlDumper, TextDumper};
use twig::profiler::{Profile, Times};

/// Whether `actual` matches the PHPUnit format from `f` on (`%d` one or
/// more digits with an optional sign, `%s` one or more characters but
/// line breaks, `%%` a `%`).
fn matches(f: &[u8], actual: &[u8]) -> bool {
    match f {
        [] => actual.is_empty() || actual == b"\n",
        [b'%', b'%', rest @ ..] => actual.first() == Some(&b'%') && matches(rest, &actual[1..]),
        [b'%', b'd', rest @ ..] => {
            let sign = usize::from(matches!(actual.first(), Some(b'+' | b'-')));
            let digits = actual[sign..]
                .iter()
                .take_while(|b| b.is_ascii_digit())
                .count();
            (1..=digits)
                .rev()
                .any(|n| matches(rest, &actual[sign + n..]))
        }
        [b'%', b's', rest @ ..] => {
            let chars = actual
                .iter()
                .take_while(|&&b| b != b'\n' && b != b'\r')
                .count();
            (1..=chars).rev().any(|n| matches(rest, &actual[n..]))
        }
        [c, rest @ ..] => actual.first() == Some(c) && matches(rest, &actual[1..]),
    }
}

/// `assertStringMatchesFormat($format, $actual)`.
fn assert_matches_format(format: &str, actual: &[u8]) {
    assert!(
        matches(format.as_bytes(), actual),
        "{:?} does not match the format {format:?}",
        String::from_utf8_lossy(actual)
    );
}

/// `generateProfile($name, $duration, $type, $templateName, $subProfiles)`:
/// started at 0, ended at `$duration`.
fn generate_profile(
    name: &str,
    duration: f64,
    kind: &str,
    template_name: &str,
    sub_profiles: Vec<Rc<Profile>>,
) -> Rc<Profile> {
    let profile = Profile::new(template_name, kind, name);
    profile.set_profiles(sub_profiles);
    profile.set_times(
        Some(Times::default()),
        Some(Times {
            wt: duration,
            ..Times::default()
        }),
    );
    Rc::new(profile)
}

fn index_profile(sub_profiles: Vec<Rc<Profile>>) -> Rc<Profile> {
    generate_profile("main", 1.0, "template", "index.twig", sub_profiles)
}

fn embedded_block_profile() -> Rc<Profile> {
    generate_profile("body", 0.0001, "block", "embedded.twig", Vec::new())
}

fn embedded_template_profile(sub_profiles: Vec<Rc<Profile>>) -> Rc<Profile> {
    generate_profile("main", 0.0001, "template", "embedded.twig", sub_profiles)
}

fn included_template_profile() -> Rc<Profile> {
    generate_profile("main", 0.0001, "template", "included.twig", Vec::new())
}

fn macro_profile() -> Rc<Profile> {
    generate_profile("foo", 0.0001, "macro", "index.twig", Vec::new())
}

/// `getProfile()`.
fn get_profile() -> Profile {
    let profile = Profile::new("main", Profile::ROOT, "main");
    profile.set_profiles(vec![index_profile(vec![
        embedded_block_profile(),
        embedded_template_profile(vec![included_template_profile()]),
        macro_profile(),
        embedded_template_profile(vec![included_template_profile()]),
    ])]);
    profile
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|w| w == needle.as_bytes())
}

/// TextTest.php.
mod text_test {
    use super::*;

    #[test]
    fn testDump() {
        let dumper = TextDumper;
        assert_matches_format(
            "main %d.%dms/%d%
└ index.twig %d.%dms/%d%
  └ embedded.twig::block(body)
  └ embedded.twig
  │ └ included.twig
  └ index.twig::macro(foo)
  └ embedded.twig
    └ included.twig
",
            &dumper.dump(&get_profile()),
        );
    }
}

/// HtmlTest.php.
mod html_test {
    use super::*;

    #[test]
    fn testDump() {
        let dumper = HtmlDumper;
        assert_matches_format(
            "<pre>main <span style=\"color: #d44\">%d.%dms/%d%</span>
└ <span style=\"background-color: #ffd\">index.twig</span> <span style=\"color: #d44\">%d.%dms/%d%</span>
  └ embedded.twig::block(<span style=\"background-color: #dfd\">body</span>)
  └ <span style=\"background-color: #ffd\">embedded.twig</span>
  │ └ <span style=\"background-color: #ffd\">included.twig</span>
  └ index.twig::macro(<span style=\"background-color: #ddf\">foo</span>)
  └ <span style=\"background-color: #ffd\">embedded.twig</span>
    └ <span style=\"background-color: #ffd\">included.twig</span>
</pre>",
            &dumper.dump(&get_profile()),
        );
    }

    #[test]
    fn testDumpEscapesTemplateAndProfileNames() {
        let root = Profile::new("main", Profile::ROOT, "main");
        let child = Profile::new("<img src=x onerror=alert(1)>", Profile::TEMPLATE, "main");
        let grandchild = Profile::new(
            "<img src=x onerror=alert(2)>",
            Profile::MACRO,
            "<img src=x onerror=alert(3)>",
        );

        child.set_profiles(vec![Rc::new(grandchild)]);
        root.set_profiles(vec![Rc::new(child)]);

        let output = HtmlDumper.dump(&root);

        assert!(!contains(&output, "<img src=x onerror=alert(1)>"));
        assert!(!contains(&output, "<img src=x onerror=alert(2)>"));
        assert!(!contains(&output, "<img src=x onerror=alert(3)>"));
        assert!(contains(&output, "&lt;img src=x onerror=alert(1)&gt;"));
        assert!(contains(&output, "&lt;img src=x onerror=alert(2)&gt;"));
        assert!(contains(&output, "&lt;img src=x onerror=alert(3)&gt;"));
    }

    #[test]
    fn testDumpEscapesRootProfileName() {
        let root = Profile::new(
            "template-name",
            Profile::ROOT,
            "<img src=x onerror=alert(1)>",
        );

        let output = HtmlDumper.dump(&root);

        assert!(!contains(&output, "<img src=x onerror=alert(1)>"));
        assert!(contains(&output, "&lt;img src=x onerror=alert(1)&gt;"));
    }
}

/// BlackfireTest.php.
mod blackfire_test {
    use super::*;

    #[test]
    fn testDump() {
        let dumper = BlackfireDumper;
        assert_matches_format(
            "file-format: BlackfireProbe
cost-dimensions: wt mu pmu
request-start: %d.%d

main()//1 %d %d %d
main()==>index.twig//1 %d %d %d
index.twig==>embedded.twig::block(body)//1 %d %d 0
index.twig==>embedded.twig//2 %d %d %d
embedded.twig==>included.twig//2 %d %d %d
index.twig==>index.twig::macro(foo)//1 %d %d %d",
            &dumper.dump(&get_profile()),
        );
    }
}

/// The format matcher itself.
#[test]
fn matches_format() {
    assert!(matches(b"a %d.%dms/%d%", b"a 1000.00ms/100%"));
    assert!(matches(b"x%sy", b"x-a-y\n"));
    assert!(!matches(b"x%sy", b"xy"));
    assert!(!matches(b"%d", b"a"));
    assert!(matches(b"100%%", b"100%"));
}
