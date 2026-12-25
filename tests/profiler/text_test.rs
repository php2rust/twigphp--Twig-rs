//! TextTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689.
//! Names and assertions are PHPUnit's.
//!
//! Upstream: twig/twig tests/Profiler/Dumper/TextTest.php

use twig::profiler::dumper::{BaseDumper, TextDumper};

use super::{assert_matches_format, get_profile};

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
