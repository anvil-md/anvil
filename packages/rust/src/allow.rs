//! The §8.3 allowlists. `swatch=`, `font=` and `img=` are agent-authored text
//! that lands where escaping alone is not enough: a style attribute, an
//! image source, another protocol's URL field. They are allowlisted, not
//! sanitized: a value that fails is dropped, never escaped into place.
//!
//! Here rather than in each renderer because every surface that draws a row
//! needs the same answer, a native host checking a live row a function
//! returned (§4.1.2) included. Each is the reference's regex, written out.

use crate::js;

/// A `swatch=` color a renderer may put in a style attribute: `#` and 3 to 8
/// hex digits, either case, trimmed. `None` for anything else, `rgb()` and
/// color names included.
///
/// ```
/// use anvil_md::safe_color;
///
/// assert_eq!(safe_color(" #1F2a3b "), Some("#1F2a3b"));
/// assert_eq!(safe_color("red"), None);
/// assert_eq!(safe_color("#fff;background:url(x)"), None);
/// ```
#[must_use]
pub fn safe_color(color: &str) -> Option<&str> {
    let t = js::trim(color);
    let hex = t.strip_prefix('#')?;
    ((3..=8).contains(&hex.len()) && hex.bytes().all(|b| b.is_ascii_hexdigit())).then_some(t)
}

/// A `font=` family name a renderer may put in a style attribute: trimmed,
/// one leading and one trailing quote dropped, then a letter, digit or `_`
/// and at most 48 more of those, spaces or `-`. No quotes, no `url()`.
///
/// ```
/// use anvil_md::safe_font;
///
/// assert_eq!(safe_font(" 'IBM Plex Sans' "), Some("IBM Plex Sans"));
/// assert_eq!(safe_font("Inter, sans-serif"), None);
/// assert_eq!(safe_font("x\");background:url(y"), None);
/// ```
#[must_use]
pub fn safe_font(font: &str) -> Option<&str> {
    let t = js::trim(font);
    let t = t.strip_prefix(['"', '\'']).unwrap_or(t);
    let t = t.strip_suffix(['"', '\'']).unwrap_or(t);
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let (&first, rest) = t.as_bytes().split_first()?;
    (word(first) && rest.len() <= 48 && rest.iter().all(|&b| word(b) || b == b' ' || b == b'-'))
        .then_some(t)
}

/// An `img=` address a renderer may load: `http://` or `https://`, either
/// case, trimmed, then at least one character and none that is a space or
/// could close the attribute it lands in (`"`, `'`, `<`, `>`).
///
/// ```
/// use anvil_md::safe_url;
///
/// assert_eq!(safe_url("HTTPS://example.com/a.png"), Some("HTTPS://example.com/a.png"));
/// assert_eq!(safe_url("javascript:alert(1)"), None);
/// assert_eq!(safe_url("https://x.y/\" onerror=\"z"), None);
/// ```
#[must_use]
pub fn safe_url(url: &str) -> Option<&str> {
    let t = js::trim(url);
    let scheme = |s: &str| t.get(..s.len()).is_some_and(|p| p.eq_ignore_ascii_case(s));
    let rest = if scheme("https://") {
        &t[8..]
    } else if scheme("http://") {
        &t[7..]
    } else {
        return None;
    };
    let open = |c: char| !js::is_space(c) && !matches!(c, '"' | '\'' | '<' | '>');
    (!rest.is_empty() && rest.chars().all(open)).then_some(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_color_is_hex_and_nothing_else() {
        for yes in ["#fff", "#FFF", "#a1b2c3d4", "\u{feff}#123\u{2028}"] {
            assert!(safe_color(yes).is_some(), "{yes:?}");
        }
        for no in [
            "",
            "#",
            "#ff",
            "#123456789",
            "#ggg",
            "fff",
            "# fff",
            "#ff f",
            "#ＦＦＦ",
        ] {
            assert_eq!(safe_color(no), None, "{no:?}");
        }
    }

    #[test]
    fn a_font_drops_one_quote_at_each_end_whether_or_not_they_pair() {
        assert_eq!(safe_font("\"Inter'"), Some("Inter"));
        assert_eq!(safe_font("''Inter''"), None);
        assert_eq!(safe_font("\""), None);
        assert_eq!(safe_font("_mono-2 x"), Some("_mono-2 x"));
        assert_eq!(safe_font("-mono"), None);
        assert_eq!(safe_font("Ünï"), None);
        assert_eq!(safe_font("a\tb"), None);
        assert!(safe_font(&"a".repeat(49)).is_some());
        assert_eq!(safe_font(&"a".repeat(50)), None);
    }

    #[test]
    fn a_url_is_http_with_nothing_that_closes_an_attribute() {
        assert_eq!(safe_url("http://x"), Some("http://x"));
        assert_eq!(safe_url("hTtPs://x/ü?q=1#f"), Some("hTtPs://x/ü?q=1#f"));
        for no in [
            "https://",
            "http:/x",
            "ftp://x",
            "//x",
            "https://x y",
            "https://x\u{a0}y",
            "https://x<y",
            "https://x'y",
            "httpsː//x",
        ] {
            assert_eq!(safe_url(no), None, "{no:?}");
        }
    }
}
