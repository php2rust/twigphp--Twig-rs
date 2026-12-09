//! TextTest.php at twig/twig 8c737079b726af72ff8ef3c595be9f6a810ea1ef.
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
