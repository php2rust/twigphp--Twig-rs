//! Port of Twig\Runtime\EscaperRuntime.php: the `escape` filter's
//! strategies (`html`, `js`, `css`, `html_attr`, `html_attr_relaxed`,
//! `url`), custom escapers and safe classes.
//!
//! `js`, `css`, `html_attr` and `html_attr_relaxed` convert a string of
//! another charset to UTF-8 and back with php2rs-ext-iconv, as does `html`
//! for a charset that `htmlspecialchars()` does not know. `html` escapes
//! the bytes of the charsets it knows: a sequence that is invalid in a
//! multibyte one (`Big5`, `EUC-JP`…) is kept, where PHP substitutes it.
//!
//! Upstream: twig/twig src/Runtime/EscaperRuntime.php

use std::collections::HashMap;
use std::fmt::Write as _;
use std::{fmt, str};

use php2rs_compatibility_tools::value::{Object, PhpString, Value, url};

use crate::error::Error;
use crate::markup::Markup;
use crate::runtime::core::iconv_string;
use crate::runtime::{self};

/// A custom escaper: the string and the charset.
pub type EscaperFn = fn(&[u8], &[u8]) -> Result<Vec<u8>, Error>;

/// `EscaperRuntime`.
#[derive(Clone)]
pub struct EscaperRuntime {
    charset: Vec<u8>,
    escapers: Vec<(Vec<u8>, EscaperFn)>,
    safe_classes: HashMap<String, Vec<Vec<u8>>>,
}

impl fmt::Debug for EscaperRuntime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EscaperRuntime").finish_non_exhaustive()
    }
}

const BUILT_IN: [&str; 6] = ["html", "js", "url", "css", "html_attr", "html_attr_relaxed"];

/// `IMPLIED_STRATEGIES`: whether a value that is safe for the declared
/// strategy is safe for `strategy` too.
#[must_use]
pub fn implies(declared: &[u8], strategy: &[u8]) -> bool {
    declared == b"all"
        || declared == strategy
        || match declared {
            b"html_attr" => matches!(strategy, b"html_attr_relaxed" | b"html"),
            b"html_attr_relaxed" => strategy == b"html",
            _ => false,
        }
}

impl EscaperRuntime {
    #[must_use]
    pub fn new(charset: &[u8]) -> Self {
        Self {
            charset: charset.to_vec(),
            escapers: Vec::new(),
            safe_classes: HashMap::new(),
        }
    }

    /// `setEscaper()`.
    pub fn set_escaper(&mut self, strategy: &[u8], escaper: EscaperFn) {
        if let Some(slot) = self.escapers.iter_mut().find(|(s, _)| s == strategy) {
            slot.1 = escaper;
        } else {
            self.escapers.push((strategy.to_vec(), escaper));
        }
    }

    /// `array_keys(getEscapers())`.
    #[must_use]
    pub fn escaper_names(&self) -> Vec<Vec<u8>> {
        self.escapers.iter().map(|(s, _)| s.clone()).collect()
    }

    /// `addSafeClass()`.
    pub fn add_safe_class(&mut self, class: &str, strategies: &[&[u8]]) {
        let class = class.trim_start_matches('\\').to_owned();
        let entry = self.safe_classes.entry(class).or_default();
        entry.extend(strategies.iter().map(|s| s.to_vec()));
    }

    /// `setSafeClasses()`.
    pub fn set_safe_classes(&mut self, classes: &[(&str, &[&[u8]])]) {
        self.safe_classes.clear();
        for (class, strategies) in classes {
            self.add_safe_class(class, strategies);
        }
    }

    fn is_safe_class(&self, object: &Object, strategy: &[u8]) -> bool {
        let matches = |strategies: &Vec<Vec<u8>>| {
            strategies
                .iter()
                .any(|declared| implies(declared, strategy))
        };
        if let Some(strategies) = self.safe_classes.get(object.class()) {
            return matches(strategies);
        }
        self.safe_classes
            .iter()
            .any(|(class, strategies)| object.instance_of(class) && matches(strategies))
    }

    /// `escape($string, $strategy, $charset, $autoescape)`.
    pub fn escape(
        &self,
        value: &Value,
        strategy: &[u8],
        charset: Option<&[u8]>,
        autoescape: bool,
    ) -> Result<Value, Error> {
        if autoescape
            && let Value::Object(object) = value
            && let Some(markup) = object.downcast_ref::<Markup>()
        {
            if markup.is_safe_for(strategy) {
                return Ok(value.clone());
            }
            let content = Value::String(markup.content().clone());
            return self.escape(&content, strategy, charset, false);
        }
        let mut is_string = true;
        let string: PhpString = match value {
            Value::String(s) => s.clone(),
            Value::Object(o) if o.is_stringable() => {
                if autoescape && self.is_safe_class(o, strategy) {
                    return Ok(Value::String(o.to_php_string().unwrap_or_default()));
                }
                o.to_php_string().unwrap_or_default()
            }
            other if BUILT_IN.iter().any(|s| s.as_bytes() == strategy) => {
                // the input as is (which can be of any type)
                return Ok(other.clone());
            }
            // a custom escaper gets the value itself in PHP (`'' === $string`
            // is false for null); a Rust escaper takes bytes, so its string
            other => {
                is_string = false;
                runtime::to_php_string(other)?
            }
        };
        if is_string && string.is_empty() {
            return Ok(Value::String(PhpString::default()));
        }
        let charset = match charset {
            Some(c) if !c.is_empty() => c,
            _ => &self.charset,
        };
        let s = string.as_bytes();
        let escaped = match strategy {
            // most strings of a page have nothing to escape
            b"html" if charset == b"UTF-8" && is_plain_html(s) => {
                return Ok(Value::String(string));
            }
            b"html" if charset == b"UTF-8" => html(s),
            b"html" if is_html_charset(charset) => {
                let mut out = Vec::with_capacity(s.len());
                html_special_chars(s, &mut out);
                out
            }
            b"html" => through_utf8(s, charset, |s| Ok(html(s)))?,
            b"js" => through_utf8(s, charset, |s| Ok(js(valid_utf8(s)?)))?,
            b"css" => through_utf8(s, charset, |s| Ok(css(valid_utf8(s)?)))?,
            b"html_attr" => through_utf8(s, charset, |s| Ok(html_attr(valid_utf8(s)?, false)))?,
            b"html_attr_relaxed" => {
                through_utf8(s, charset, |s| Ok(html_attr(valid_utf8(s)?, true)))?
            }
            b"url" => url::rawurlencode(s),
            _ => {
                if let Some((_, escaper)) = self.escapers.iter().find(|(name, _)| name == strategy)
                {
                    escaper(s, charset)?
                } else {
                    let mut valid: Vec<String> = BUILT_IN.iter().map(|s| (*s).to_owned()).collect();
                    valid.extend(
                        self.escapers
                            .iter()
                            .map(|(n, _)| String::from_utf8_lossy(n).into_owned()),
                    );
                    return Err(Error::runtime(
                        format!(
                            "Invalid escaping strategy \"{}\" (valid ones: \"{}\").",
                            String::from_utf8_lossy(strategy),
                            valid.join("\", \"")
                        ),
                        -1,
                        None,
                    ));
                }
            }
        };
        Ok(Value::String(PhpString::from(escaped)))
    }
}

/// Escapes a string of `charset` in UTF-8, and converts the result back.
fn through_utf8(
    s: &[u8],
    charset: &[u8],
    escape: impl FnOnce(&[u8]) -> Result<Vec<u8>, Error>,
) -> Result<Vec<u8>, Error> {
    // `iconv()` reads an empty name as the charset of the locale
    if matches!(charset, b"UTF-8" | b"") {
        return escape(s);
    }
    let escaped = escape(&iconv_string(s, b"UTF-8", charset)?)?;
    iconv_string(&escaped, charset, b"UTF-8")
}

/// `$htmlspecialcharsCharsets`: the charsets other than UTF-8 that
/// `htmlspecialchars()` knows.
fn is_html_charset(charset: &[u8]) -> bool {
    const CHARSETS: [&str; 30] = [
        "ISO-8859-1",
        "ISO8859-1",
        "ISO-8859-15",
        "ISO8859-15",
        "CP866",
        "IBM866",
        "866",
        "CP1251",
        "WINDOWS-1251",
        "WIN-1251",
        "1251",
        "CP1252",
        "WINDOWS-1252",
        "1252",
        "KOI8-R",
        "KOI8-RU",
        "KOI8R",
        "BIG5",
        "950",
        "GB2312",
        "936",
        "BIG5-HKSCS",
        "SHIFT_JIS",
        "SJIS",
        "932",
        "EUC-JP",
        "EUCJP",
        "ISO8859-5",
        "ISO-8859-5",
        "MACROMAN",
    ];
    CHARSETS
        .iter()
        .any(|known| known.as_bytes().eq_ignore_ascii_case(charset))
}

fn valid_utf8(s: &[u8]) -> Result<&str, Error> {
    str::from_utf8(s).map_err(|_| {
        Error::runtime(
            "The string to escape is not a valid UTF-8 string.",
            -1,
            None,
        )
    })
}

/// Whether [`html`] gives the string as it is: valid UTF-8 without a
/// character that it writes as a reference.
fn is_plain_html(s: &[u8]) -> bool {
    !s.iter()
        .any(|b| matches!(b, b'&' | b'"' | b'\'' | b'<' | b'>'))
        && str::from_utf8(s).is_ok()
}

/// `htmlspecialchars($string, ENT_QUOTES | ENT_SUBSTITUTE, 'UTF-8')`.
#[must_use]
pub fn html(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut rest = s;
    loop {
        let valid = str::from_utf8(rest).map_or_else(|e| e.valid_up_to(), str::len);
        let (text, invalid) = rest.split_at(valid);
        html_special_chars(text, &mut out);
        if invalid.is_empty() {
            return out;
        }
        out.extend_from_slice("\u{FFFD}".as_bytes());
        rest = &invalid[substituted_length(invalid)..];
    }
}

/// How many bytes of an invalid UTF-8 sequence `ENT_SUBSTITUTE` replaces
/// by one U+FFFD, as recorded from PHP 8.4.27: the bytes the first one
/// announces, up to one that can start a character.
fn substituted_length(invalid: &[u8]) -> usize {
    let announced = match invalid[0] {
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => 1,
    };
    let starts_a_character = |b: u8| matches!(b, 0x00..=0x7F | 0xC2..=0xF4);
    invalid
        .iter()
        .take(announced)
        .skip(1)
        .take_while(|&&b| !starts_a_character(b))
        .count()
        + 1
}

/// Appends `s` with `& " ' < >` as references.
fn html_special_chars(s: &[u8], out: &mut Vec<u8>) {
    // the characters between two references are copied together
    let mut copied = 0;
    for (i, b) in s.iter().enumerate() {
        let reference: &[u8] = match b {
            b'&' => b"&amp;",
            b'"' => b"&quot;",
            b'\'' => b"&#039;",
            b'<' => b"&lt;",
            b'>' => b"&gt;",
            _ => continue,
        };
        out.extend_from_slice(&s[copied..i]);
        out.extend_from_slice(reference);
        copied = i + 1;
    }
    out.extend_from_slice(&s[copied..]);
}

fn js(s: &str) -> Vec<u8> {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, ',' | '.' | '_') {
            out.push(c);
            continue;
        }
        let short = match c {
            '\\' => Some("\\\\"),
            '/' => Some("\\/"),
            '\u{8}' => Some("\\b"),
            '\u{c}' => Some("\\f"),
            '\n' => Some("\\n"),
            '\r' => Some("\\r"),
            '\t' => Some("\\t"),
            _ => None,
        };
        if let Some(short) = short {
            out.push_str(short);
            continue;
        }
        let codepoint = u32::from(c);
        if codepoint < 0x10000 {
            let _ = write!(out, "\\u{codepoint:04X}");
        } else {
            let u = codepoint - 0x10000;
            let high = 0xd800 | (u >> 10);
            let low = 0xdc00 | (u & 0x3ff);
            let _ = write!(out, "\\u{high:04X}\\u{low:04X}");
        }
    }
    out.into_bytes()
}

fn css(s: &str) -> Vec<u8> {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else {
            let _ = write!(out, "\\{:X} ", u32::from(c));
        }
    }
    out.into_bytes()
}

fn html_attr(s: &str, relaxed: bool) -> Vec<u8> {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let kept = c.is_ascii_alphanumeric()
            || matches!(c, ',' | '.' | '-' | '_')
            || (relaxed && matches!(c, ':' | '@' | '[' | ']'));
        if kept {
            out.push(c);
            continue;
        }
        let ord = u32::from(c);
        // the first byte of the UTF-8 sequence, as PHP reads ord($chr[0])
        let first = c
            .to_string()
            .as_bytes()
            .first()
            .copied()
            .map_or(0, u32::from);
        if (first <= 0x1f && !matches!(c, '\t' | '\n' | '\r')) || (0x7f..=0x9f).contains(&first) {
            out.push_str("&#xFFFD;");
            continue;
        }
        if c.len_utf8() == 1 {
            match ord {
                34 => out.push_str("&quot;"),
                38 => out.push_str("&amp;"),
                60 => out.push_str("&lt;"),
                62 => out.push_str("&gt;"),
                _ => {
                    let _ = write!(out, "&#x{ord:02X};");
                }
            }
            continue;
        }
        let _ = write!(out, "&#x{ord:04X};");
    }
    out.into_bytes()
}
