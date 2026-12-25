//! SourceTest.php at twig/twig 8e37d923b298a6a82023b741ec49db46bf443689.
//! Names and assertions are PHPUnit's. The offset is a `usize`, so the
//! last assertion (`getColumn(-1)` is null) cannot be written: a negative
//! offset does not type-check.
//!
//! Upstream: twig/twig tests/SourceTest.php

use std::cell::Cell;

use twig::Source;

#[test]
fn testGetColumn() {
    let source = Source::new("foo\nbarbaz\nqux", "index");

    // first line: column is the 1-based offset
    assert_eq!(1, source.column(0));
    assert_eq!(3, source.column(2));

    // a "\n" closes the line; the next character starts a new line at column 1
    assert_eq!(1, source.column(4));
    assert_eq!(4, source.column(7));

    // "\r\n" and "\r" also close the line
    assert_eq!(1, Source::new("foo\r\nbar", "index").column(5));
    assert_eq!(1, Source::new("foo\rbar", "index").column(4));
}

#[test]
fn testGetPathCallsAClosureOnce() {
    let calls = Cell::new(0);
    let source = Source::with_lazy_path("", "index");
    let path = || {
        calls.set(calls.get() + 1);
        b"/path/to/index".to_vec()
    };

    assert_eq!(0, calls.get());
    assert_eq!(b"/path/to/index", source.resolve_path(path));
    assert_eq!(b"/path/to/index", source.resolve_path(path));
    assert_eq!(b"/path/to/index", source.path());
    assert_eq!(1, calls.get());
}
