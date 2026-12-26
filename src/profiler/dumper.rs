//! Port of Twig\Profiler\Dumper: a profile as a text tree
//! ([`TextDumper`]), an HTML tree ([`HtmlDumper`]), or a Blackfire probe
//! file ([`BlackfireDumper`]).
//!
//! `BaseDumper` is the [`BaseDumper`] trait: the tree walk is
//! [`BaseDumper::dump`], the subclasses' hooks its required methods.
//!
//! Upstream: twig/twig src/Profiler/Dumper/BaseDumper.php src/Profiler/Dumper/TextDumper.php src/Profiler/Dumper/HtmlDumper.php src/Profiler/Dumper/BlackfireDumper.php

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use php2rs_compatibility_tools::value::Value;

use super::Profile;
use crate::runtime::core::php_sprintf;
use crate::runtime::escaper::html;

/// `sprintf($format, ...$values)` for the dumpers' formats, which do not
/// fail.
fn sprintf(format: &str, values: &[Value]) -> Vec<u8> {
    php_sprintf(format.as_bytes(), values).unwrap_or_default()
}

/// `BaseDumper`.
pub trait BaseDumper {
    /// `formatTemplate($profile, $prefix)`.
    fn format_template(&self, profile: &Profile, prefix: &[u8]) -> Vec<u8>;

    /// `formatNonTemplate($profile, $prefix)`.
    fn format_non_template(&self, profile: &Profile, prefix: &[u8]) -> Vec<u8>;

    /// `formatTime($profile, $percent)`.
    fn format_time(&self, profile: &Profile, percent: f64) -> Vec<u8>;

    /// `formatRoot($profile)`.
    fn format_root(&self, profile: &Profile) -> Vec<u8> {
        profile.name().to_vec()
    }

    /// `dump($profile)`.
    fn dump(&self, profile: &Profile) -> Vec<u8> {
        let mut root = 0.0;
        dump_profile(self, profile, &mut root, b"", false)
    }
}

/// `dumpProfile($profile, $prefix, $sibling)`; `root` is `$this->root`.
fn dump_profile<D: BaseDumper + ?Sized>(
    dumper: &D,
    profile: &Profile,
    root: &mut f64,
    prefix: &[u8],
    sibling: bool,
) -> Vec<u8> {
    let mut prefix = prefix.to_vec();
    let start = if profile.is_root() {
        *root = profile.duration();
        dumper.format_root(profile)
    } else {
        let start = if profile.is_template() {
            dumper.format_template(profile, &prefix)
        } else {
            dumper.format_non_template(profile, &prefix)
        };
        prefix.extend_from_slice(if sibling { "│ ".as_bytes() } else { b"  " });
        start
    };

    let percent = if *root == 0.0 {
        0.0
    } else {
        profile.duration() / *root * 100.0
    };

    let mut str = start;
    if profile.duration() * 1000.0 >= 1.0 {
        str.push(b' ');
        str.extend(dumper.format_time(profile, percent));
    }
    str.push(b'\n');

    let profiles = profile.profiles();
    let count = profiles.len();
    for (i, p) in profiles.iter().enumerate() {
        str.extend(dump_profile(dumper, p, root, &prefix, i + 1 != count));
    }

    str
}

/// `TextDumper`.
#[derive(Debug, Default, Clone, Copy)]
pub struct TextDumper;

impl BaseDumper for TextDumper {
    fn format_template(&self, profile: &Profile, prefix: &[u8]) -> Vec<u8> {
        let mut out = prefix.to_vec();
        out.extend_from_slice("└ ".as_bytes());
        out.extend_from_slice(profile.template());
        out
    }

    fn format_non_template(&self, profile: &Profile, prefix: &[u8]) -> Vec<u8> {
        let mut out = prefix.to_vec();
        out.extend_from_slice("└ ".as_bytes());
        out.extend_from_slice(profile.template());
        out.extend_from_slice(b"::");
        out.extend_from_slice(profile.kind());
        out.push(b'(');
        out.extend_from_slice(profile.name());
        out.push(b')');
        out
    }

    fn format_time(&self, profile: &Profile, percent: f64) -> Vec<u8> {
        sprintf(
            "%.2fms/%.0f%%",
            &[
                Value::Float(profile.duration() * 1000.0),
                Value::Float(percent),
            ],
        )
    }
}

/// `HtmlDumper`.
#[derive(Debug, Default, Clone, Copy)]
pub struct HtmlDumper;

impl HtmlDumper {
    /// `self::$colors[$type] ?? 'auto'`.
    const fn color(kind: &[u8]) -> &'static str {
        match kind {
            b"block" => "#dfd",
            b"macro" => "#ddf",
            b"template" => "#ffd",
            b"big" => "#d44",
            _ => "auto",
        }
    }
}

impl BaseDumper for HtmlDumper {
    /// `'<pre>'.parent::dump($profile).'</pre>'`.
    fn dump(&self, profile: &Profile) -> Vec<u8> {
        let mut root = 0.0;
        let mut out = b"<pre>".to_vec();
        out.extend(dump_profile(self, profile, &mut root, b"", false));
        out.extend_from_slice(b"</pre>");
        out
    }

    fn format_root(&self, profile: &Profile) -> Vec<u8> {
        html(profile.name())
    }

    fn format_template(&self, profile: &Profile, prefix: &[u8]) -> Vec<u8> {
        let mut out = prefix.to_vec();
        out.extend_from_slice("└ <span style=\"background-color: ".as_bytes());
        out.extend_from_slice(Self::color(b"template").as_bytes());
        out.extend_from_slice(b"\">");
        out.extend(html(profile.template()));
        out.extend_from_slice(b"</span>");
        out
    }

    fn format_non_template(&self, profile: &Profile, prefix: &[u8]) -> Vec<u8> {
        let mut out = prefix.to_vec();
        out.extend_from_slice("└ ".as_bytes());
        out.extend(html(profile.template()));
        out.extend_from_slice(b"::");
        out.extend_from_slice(profile.kind());
        out.extend_from_slice(b"(<span style=\"background-color: ");
        out.extend_from_slice(Self::color(profile.kind()).as_bytes());
        out.extend_from_slice(b"\">");
        out.extend(html(profile.name()));
        out.extend_from_slice(b"</span>)");
        out
    }

    fn format_time(&self, profile: &Profile, percent: f64) -> Vec<u8> {
        let color = if percent > 20.0 {
            Self::color(b"big")
        } else {
            "auto"
        };
        sprintf(
            "<span style=\"color: %s\">%.2fms/%.0f%%</span>",
            &[
                Value::from(color),
                Value::Float(profile.duration() * 1000.0),
                Value::Float(percent),
            ],
        )
    }
}

/// One edge of a Blackfire profile: calls, wall time, memory, peak
/// memory.
#[derive(Debug, Clone, Copy, Default)]
struct Costs {
    ct: i64,
    wt: f64,
    mu: i64,
    pmu: i64,
}

/// `BlackfireDumper`.
#[derive(Debug, Default, Clone, Copy)]
pub struct BlackfireDumper;

impl BlackfireDumper {
    /// `dump($profile)`.
    #[must_use]
    #[expect(clippy::unused_self, reason = "PHP's instance method `dump()`")]
    pub fn dump(self, profile: &Profile) -> Vec<u8> {
        let mut data = Edges::default();
        Self::dump_profile(b"main()", profile, &mut data);
        Self::dump_children(b"main()", profile, &mut data);

        let start = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64());
        let mut str =
            b"file-format: BlackfireProbe\ncost-dimensions: wt mu pmu\nrequest-start: ".to_vec();
        str.extend(sprintf("%f", &[Value::Float(start)]));

        str.extend_from_slice(b"\n\n");

        // "$name//{$values['ct']} {$values['wt']} {$values['mu']} {$values['pmu']}\n"
        for name in &data.order {
            let costs = data.costs[name];
            str.extend_from_slice(name);
            str.extend_from_slice(format!("//{} ", costs.ct).as_bytes());
            str.extend(
                Value::Float(costs.wt)
                    .to_php_string()
                    .map_or_else(Vec::new, |wt| wt.as_bytes().to_vec()),
            );
            str.extend_from_slice(format!(" {} {}\n", costs.mu, costs.pmu).as_bytes());
        }

        str
    }

    /// `dumpChildren($parent, $profile, $data)`.
    fn dump_children(parent: &[u8], profile: &Profile, data: &mut Edges) {
        for p in profile.profiles() {
            let name = if p.is_template() {
                p.template().to_vec()
            } else {
                let mut name = p.template().to_vec();
                name.extend_from_slice(b"::");
                name.extend_from_slice(p.kind());
                name.push(b'(');
                name.extend_from_slice(p.name());
                name.push(b')');
                name
            };
            let mut edge = parent.to_vec();
            edge.extend_from_slice(b"==>");
            edge.extend_from_slice(&name);
            Self::dump_profile(&edge, &p, data);
            Self::dump_children(&name, &p, data);
        }
    }

    /// `dumpProfile($edge, $profile, $data)`.
    fn dump_profile(edge: &[u8], profile: &Profile, data: &mut Edges) {
        let wt = (profile.duration() * 1_000_000.0).floor();
        if let Some(costs) = data.costs.get_mut(edge) {
            costs.ct += 1;
            costs.wt += wt;
            costs.mu += profile.memory_usage();
            costs.pmu += profile.peak_memory_usage();
        } else {
            data.order.push(edge.to_vec());
            data.costs.insert(
                edge.to_vec(),
                Costs {
                    ct: 1,
                    wt,
                    mu: profile.memory_usage(),
                    pmu: profile.peak_memory_usage(),
                },
            );
        }
    }
}

/// `$data`: the edges in the order they were first seen, and their costs.
#[derive(Default)]
struct Edges {
    order: Vec<Vec<u8>>,
    costs: HashMap<Vec<u8>, Costs>,
}
