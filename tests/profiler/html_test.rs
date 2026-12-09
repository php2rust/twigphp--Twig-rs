//! HtmlTest.php at twig/twig 8c737079b726af72ff8ef3c595be9f6a810ea1ef.
//! Names and assertions are PHPUnit's.
//!
//! Upstream: twig/twig tests/Profiler/Dumper/HtmlTest.php

use std::rc::Rc;

use twig::profiler::Profile;
use twig::profiler::dumper::{BaseDumper, HtmlDumper};

use super::{assert_matches_format, contains, get_profile};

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
