//! The character sets an escape or a class reads to: `\d`, `\u{…}`, `[a-z-]`.

use super::{Read, Reader};
use crate::pattern::{CharSet, MAX_CP, complement, merge};

pub(super) fn single(c: u32) -> CharSet {
    vec![(c, c)]
}

/// ASCII only, on purpose: the JavaScript meaning, and the one a form means.
fn digit() -> CharSet {
    vec![(0x30, 0x39)]
}

fn word() -> CharSet {
    merge(vec![(0x30, 0x39), (0x41, 0x5a), (0x5f, 0x5f), (0x61, 0x7a)])
}

/// ECMAScript `WhiteSpace` and `LineTerminator`.
fn space() -> CharSet {
    merge(vec![
        (0x09, 0x0d),
        (0x20, 0x20),
        (0xa0, 0xa0),
        (0x1680, 0x1680),
        (0x2000, 0x200a),
        (0x2028, 0x2029),
        (0x202f, 0x202f),
        (0x205f, 0x205f),
        (0x3000, 0x3000),
        (0xfeff, 0xfeff),
    ])
}

/// `.` is every code point but the four line terminators.
pub(super) fn dot() -> CharSet {
    complement(&merge(vec![(0x0a, 0x0a), (0x0d, 0x0d), (0x2028, 0x2029)]))
}

fn class_escape(c: char) -> Option<CharSet> {
    Some(match c {
        'd' => digit(),
        'D' => complement(&digit()),
        'w' => word(),
        'W' => complement(&word()),
        's' => space(),
        'S' => complement(&space()),
        _ => return None,
    })
}

const fn control_escape(c: char) -> Option<u32> {
    match c {
        't' => Some(0x09),
        'n' => Some(0x0a),
        'v' => Some(0x0b),
        'f' => Some(0x0c),
        'r' => Some(0x0d),
        _ => None,
    }
}

/// What `\x` may escape to itself: the ECMAScript syntax characters, `/` and `-`.
fn is_identity(c: char) -> bool {
    "^$\\.*+?()[]{}|/-".contains(c)
}

impl Reader<'_> {
    /// One escape. `in_class` matters for one thing: `\b` is a backspace inside
    /// a class and a word boundary outside, and neither is in the dialect.
    pub(super) fn escape(&mut self, in_class: bool) -> Read<CharSet> {
        let Some(c) = self.take() else {
            return Err("a pattern cannot end in a lone backslash".to_owned());
        };
        if let Some(set) = class_escape(c) {
            return Ok(set);
        }
        if let Some(cp) = control_escape(c) {
            return Ok(single(cp));
        }
        let refused = match c {
            'b' | 'B' if in_class => "[\\b] is not in the dialect; write \\x08",
            'b' | 'B' => "word boundaries are not in the dialect",
            '1'..='9' | 'k' => "backreferences are not in the dialect",
            'p' | 'P' => "Unicode property escapes are not in the dialect",
            'c' => "control-letter escapes are not in the dialect",
            '0' if self.peek().is_some_and(|n| n.is_ascii_digit()) => {
                "octal escapes are not in the dialect"
            }
            '0' => return Ok(single(0)),
            'x' => return self.hex(2, 'x').map(single),
            'u' if self.peek() == Some('{') => return self.braced_code_point().map(single),
            'u' => return self.hex(4, 'u').map(single),
            _ if is_identity(c) => return Ok(single(u32::from(c))),
            _ => return Err(format!("\"\\{c}\" is not an escape in the dialect")),
        };
        Err(refused.to_owned())
    }

    /// `\u{…}`, the `\u` already read and `{` next.
    fn braced_code_point(&mut self) -> Read<u32> {
        self.take();
        let mut hex = String::new();
        while let Some(c) = self.peek().filter(char::is_ascii_hexdigit) {
            hex.push(c);
            self.i += 1;
        }
        if hex.is_empty() || self.take() != Some('}') {
            return Err("a \\u{…} escape with no closing brace".to_owned());
        }
        match u32::from_str_radix(&hex, 16) {
            Ok(cp) if cp <= MAX_CP => Ok(cp),
            _ => Err(format!("\\u{{{hex}}} is past the last code point")),
        }
    }

    fn hex(&mut self, n: usize, letter: char) -> Read<u32> {
        let mut value = 0;
        for _ in 0..n {
            match self.take().and_then(|c| c.to_digit(16)) {
                Some(d) => value = value * 16 + d,
                None => return Err(format!("a \\{letter} escape needs {n} hex digits")),
            }
        }
        Ok(value)
    }

    /// `[` has been read. Reads to the matching `]`.
    pub(super) fn class(&mut self) -> Read<CharSet> {
        let negated = self.peek() == Some('^');
        if negated {
            self.take();
        }
        let mut ranges = Vec::new();
        let mut first = true;
        loop {
            match self.peek() {
                None => return Err("a \"[\" that is never closed".to_owned()),
                Some(']') if !first => {
                    self.take();
                    break;
                }
                Some(']') => return Err("an empty class \"[]\" matches nothing".to_owned()),
                Some(_) => {}
            }
            first = false;
            let lo = self.class_atom()?;
            // A `-` is a range only BETWEEN two single characters. At the edges
            // it is a literal hyphen, which is how everyone writes `[a-z-]`.
            let after = self.cps.get(self.i + 1).copied();
            if self.peek() == Some('-') && after.is_some_and(|c| c != ']') {
                self.take();
                let hi = self.class_atom()?;
                ranges.push(range(&lo, &hi)?);
                continue;
            }
            ranges.extend(lo);
        }
        let set = merge(ranges);
        Ok(if negated { complement(&set) } else { set })
    }

    fn class_atom(&mut self) -> Read<CharSet> {
        match self.take() {
            Some('\\') => self.escape(true),
            Some(c) => Ok(single(u32::from(c))),
            None => Err("a \"[\" that is never closed".to_owned()),
        }
    }
}

/// `[a-z]`: both ends single characters, low end first.
fn range(lo: &[(u32, u32)], hi: &[(u32, u32)]) -> Read<(u32, u32)> {
    let (&[(a, a2)], &[(b, b2)]) = (lo, hi) else {
        return Err("a range like [\\d-z] needs a single character at each end".to_owned());
    };
    if a != a2 || b != b2 {
        return Err("a range like [\\d-z] needs a single character at each end".to_owned());
    }
    if a > b {
        return Err("a class range runs backwards".to_owned());
    }
    Ok((a, b))
}
