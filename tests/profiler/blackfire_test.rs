//! BlackfireTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689.
//! Names and assertions are PHPUnit's.
//!
//! Upstream: twig/twig tests/Profiler/Dumper/BlackfireTest.php

use twig::profiler::dumper::BlackfireDumper;

use super::{assert_matches_format, get_profile};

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
