//! The multibyte string functions the core filters call.
//!
//! `mb_strlen()`, `mb_substr()`, `mb_strtoupper()`, `mb_strtolower()`,
//! `mb_convert_case(MB_CASE_TITLE)`, and the character split of
//! `CoreExtension::splitIntoCharacters()` (`preg_match_all('/./us')`).
//!
//! Only UTF-8 is read: another charset is read as UTF-8 (PHP converts
//! with mbstring). An invalid byte counts as one character, as mbstring
//! counts it.
//!
//! Upstream: none

use std::str;

use crate::error::Error;

/// The characters of a string: each valid UTF-8 sequence, or each byte
/// of an invalid one.
#[must_use]
pub fn chars(s: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let mut rest = s;
    while !rest.is_empty() {
        match str::from_utf8(rest) {
            Ok(valid) => {
                let mut start = 0;
                for (i, c) in valid.char_indices() {
                    let end = i + c.len_utf8();
                    out.push(&rest[start..end]);
                    start = end;
                }
                break;
            }
            Err(e) => {
                let valid_up_to = e.valid_up_to();
                let valid = str::from_utf8(&rest[..valid_up_to]).unwrap_or_default();
                let mut start = 0;
                for (i, c) in valid.char_indices() {
                    let end = i + c.len_utf8();
                    out.push(&rest[start..end]);
                    start = end;
                }
                let bad = e.error_len().unwrap_or(rest.len() - valid_up_to).max(1);
                for i in 0..bad {
                    out.push(&rest[valid_up_to + i..=valid_up_to + i]);
                }
                rest = &rest[valid_up_to + bad..];
            }
        }
    }
    out
}

/// `mb_strlen($s, $charset)`.
#[must_use]
pub fn mb_strlen(s: &[u8], _charset: &[u8]) -> i64 {
    let length = str::from_utf8(s).map_or_else(|_| chars(s).len(), |text| text.chars().count());
    i64::try_from(length).unwrap_or(i64::MAX)
}

/// `mb_substr($s, $start, $length, $charset)`.
#[must_use]
pub fn mb_substr(s: &[u8], start: i64, length: Option<i64>, charset: &[u8]) -> Vec<u8> {
    let len = mb_strlen(s, charset);
    let mut from = if start < 0 {
        (len + start).max(0)
    } else {
        start.min(len)
    };
    let to = match length {
        None => len,
        Some(l) if l < 0 => (len + l).max(0),
        Some(l) => from.saturating_add(l).min(len),
    };
    if to < from {
        from = to;
    }
    let (from, to) = (
        usize::try_from(from).unwrap_or(0),
        usize::try_from(to).unwrap_or(0),
    );
    let Ok(text) = str::from_utf8(s) else {
        // mbstring writes `?` for an invalid byte
        return chars(s)[from..to]
            .iter()
            .flat_map(|c| str::from_utf8(c).map_or(&b"?"[..], str::as_bytes))
            .copied()
            .collect();
    };
    let position = |character| {
        text.char_indices()
            .nth(character)
            .map_or(s.len(), |(position, _)| position)
    };
    s[position(from)..position(to)].to_vec()
}

/// Each character changed by `ascii` or, when it is not ASCII, by `f`.
fn map_valid(s: &[u8], ascii: fn(&u8) -> u8, f: impl Fn(&str) -> String) -> Vec<u8> {
    if s.is_ascii() {
        return s.iter().map(ascii).collect();
    }
    let mut out = Vec::with_capacity(s.len());
    for c in chars(s) {
        if let [byte] = c
            && byte.is_ascii()
        {
            out.push(ascii(byte));
            continue;
        }
        match str::from_utf8(c) {
            Ok(text) => out.extend_from_slice(f(text).as_bytes()),
            Err(_) => out.push(b'?'),
        }
    }
    out
}

/// `mb_strtoupper($s, $charset)`.
pub fn mb_strtoupper(s: &[u8], _charset: &[u8]) -> Vec<u8> {
    map_valid(s, u8::to_ascii_uppercase, str::to_uppercase)
}

/// `mb_strtolower($s, $charset)`.
pub fn mb_strtolower(s: &[u8], _charset: &[u8]) -> Vec<u8> {
    map_valid(s, u8::to_ascii_lowercase, str::to_lowercase)
}

fn is_case_ignorable(c: char) -> bool {
    matches!(
        c,
        '\'' | '.'
            | ':'
            | '^'
            | '`'
            | '\u{00AD}'
            | '\u{00B7}'
            | '\u{2018}'
            | '\u{2019}'
            | '\u{2024}'
            | '\u{2027}'
    ) || ('\u{0300}'..='\u{036F}').contains(&c)
}

const fn is_cased(c: char) -> bool {
    c.is_lowercase() || c.is_uppercase()
}

/// `mb_convert_case($s, MB_CASE_TITLE, $charset)`: the first cased letter
/// of each word in title case, the others in lower case.
#[must_use]
pub fn mb_title_case(s: &[u8], _charset: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut in_word = false;
    for c in chars(s) {
        let Ok(text) = str::from_utf8(c) else {
            out.push(b'?');
            in_word = false;
            continue;
        };
        let Some(ch) = text.chars().next() else {
            continue;
        };
        if is_cased(ch) {
            if in_word {
                out.extend_from_slice(text.to_lowercase().as_bytes());
            } else {
                out.extend_from_slice(title_case_char(ch).as_bytes());
                in_word = true;
            }
        } else {
            out.extend_from_slice(text.as_bytes());
            if !is_case_ignorable(ch) {
                in_word = false;
            }
        }
    }
    out
}

fn title_case_char(c: char) -> String {
    match c {
        // the title case forms of the digraphs
        '\u{01C4}'..='\u{01C6}' => "\u{01C5}".to_owned(),
        '\u{01C7}'..='\u{01C9}' => "\u{01C8}".to_owned(),
        '\u{01CA}'..='\u{01CC}' => "\u{01CB}".to_owned(),
        '\u{01F1}'..='\u{01F3}' => "\u{01F2}".to_owned(),
        'ß' => "Ss".to_owned(),
        _ => c.to_uppercase().collect(),
    }
}

/// `CoreExtension::splitIntoCharacters()`: the characters of a UTF-8
/// string, an empty string giving one empty character.
pub fn split_into_characters(s: &[u8], name: &str) -> Result<Vec<Vec<u8>>, Error> {
    if str::from_utf8(s).is_err() {
        return Err(Error::runtime(
            format!(
                "Unable to split the string passed to \"{name}\" into characters: Malformed UTF-8 characters, possibly incorrectly encoded."
            ),
            -1,
            None,
        ));
    }
    if s.is_empty() {
        return Ok(vec![Vec::new()]);
    }
    Ok(chars(s).into_iter().map(<[u8]>::to_vec).collect())
}

/// The expected values are the answers of PHP 8.4.27.
#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    const ASCII: &[u8] = b"Hello, World 42";
    const ACCENTS: &[u8] = "Éclair à la ß".as_bytes();
    const EMOJI: &[u8] = "a😀bÇd".as_bytes();
    const INVALID: &[u8] = b"a\xc3\x89\xff b";

    #[rstest]
    #[case::ascii(ASCII, 15)]
    #[case::accents(ACCENTS, 13)]
    #[case::emoji(EMOJI, 5)]
    #[case::invalid(INVALID, 5)]
    #[case::empty(b"", 0)]
    fn strlen(#[case] string: &[u8], #[case] expected: i64) {
        assert_eq!(mb_strlen(string, b"UTF-8"), expected);
    }

    #[rstest]
    #[case::ascii(ASCII, "HELLO, WORLD 42")]
    #[case::accents(ACCENTS, "ÉCLAIR À LA SS")]
    #[case::emoji(EMOJI, "A😀BÇD")]
    #[case::invalid(INVALID, "AÉ? B")]
    #[case::empty(b"", "")]
    fn strtoupper(#[case] string: &[u8], #[case] expected: &str) {
        assert_eq!(mb_strtoupper(string, b"UTF-8"), expected.as_bytes());
    }

    #[rstest]
    #[case::ascii(ASCII, "hello, world 42")]
    #[case::accents(ACCENTS, "éclair à la ß")]
    #[case::emoji(EMOJI, "a😀bçd")]
    #[case::invalid(INVALID, "aé? b")]
    #[case::empty(b"", "")]
    fn strtolower(#[case] string: &[u8], #[case] expected: &str) {
        assert_eq!(mb_strtolower(string, b"UTF-8"), expected.as_bytes());
    }

    #[rstest]
    #[case::first(ASCII, 0, Some(1), "H")]
    #[case::rest(ASCII, 1, None, "ello, World 42")]
    #[case::from_the_end(ASCII, -3, Some(2), " 4")]
    #[case::without_the_end(ASCII, 2, Some(-2), "llo, World ")]
    #[case::end_before_start(ASCII, 9, Some(-9), "")]
    #[case::after_the_end(ASCII, 99, Some(1), "")]
    #[case::before_the_start(ASCII, -99, Some(3), "Hel")]
    #[case::accents_first(ACCENTS, 0, Some(1), "É")]
    #[case::accents_rest(ACCENTS, 1, None, "clair à la ß")]
    #[case::accents_from_the_end(ACCENTS, -3, Some(2), "a ")]
    #[case::emoji_rest(EMOJI, 1, None, "😀bÇd")]
    #[case::emoji_from_the_end(EMOJI, -3, Some(2), "bÇ")]
    #[case::emoji_without_the_end(EMOJI, 2, Some(-2), "b")]
    #[case::invalid_rest(INVALID, 1, None, "É? b")]
    #[case::invalid_from_the_end(INVALID, -3, Some(2), "? ")]
    #[case::invalid_before_the_start(INVALID, -99, Some(3), "aÉ?")]
    #[case::empty(b"", -3, Some(2), "")]
    fn substr(
        #[case] string: &[u8],
        #[case] start: i64,
        #[case] length: Option<i64>,
        #[case] expected: &str,
    ) {
        assert_eq!(
            mb_substr(string, start, length, b"UTF-8"),
            expected.as_bytes()
        );
    }
}
