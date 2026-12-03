//! The `pattern=` dialect on an @input field (§4.3.1), and its matcher.
//!
//! Not a backtracking regex engine. The pattern is agent-authored and runs
//! twice, on the human's device and on the server that receives the stamp
//! (§8.1); a backtracking engine hands the agent a way to freeze both, `(a+)+$`
//! against forty `a`s and a `b`. So the dialect compiles to a Thompson NFA and
//! is simulated state set by state set: linear in the value, whatever the
//! pattern says.
//!
//! The second reason is agreement. `\d` is ASCII in JavaScript and every
//! Unicode digit elsewhere; one engine, written from the same rules in every
//! port and pinned by the same corpus cases, cannot drift that way.

mod nfa;
mod read;

use nfa::State;

/// A pattern longer than this is refused. A field check is a shape, not a program.
const MAX_PATTERN_LENGTH: usize = 256;

/// A value longer than this never matches.
const MAX_MATCH_LENGTH: usize = 4096;

/// Sorted, merged, inclusive code point ranges.
type CharSet = Vec<(u32, u32)>;

/// A pattern that passed the dialect, ready to match.
#[derive(Clone, Debug)]
pub(crate) struct Pattern {
    states: Vec<State>,
    start: usize,
}

impl Pattern {
    /// Parse and compile. A refusal names the construct, never just "invalid":
    /// the warning is the only way the agent that wrote it learns the fix.
    pub(crate) fn compile(source: &str) -> Result<Self, String> {
        let cps: Vec<char> = source.chars().collect();
        if cps.is_empty() {
            return Err("an empty pattern checks nothing".to_owned());
        }
        if cps.len() > MAX_PATTERN_LENGTH {
            return Err(format!(
                "{} characters is past the {MAX_PATTERN_LENGTH} a pattern may have",
                cps.len()
            ));
        }
        let ast = read::Reader::new(&cps).parse()?;
        let (states, start) = nfa::build(&ast)?;
        Ok(Self { states, start })
    }

    /// What the machine costs to keep: its states plus the ranges their sets
    /// hold. A short pattern can expand to thousands of states, each with its
    /// own copy of a set.
    pub(crate) fn weight(&self) -> usize {
        self.states
            .iter()
            .map(|s| match s {
                State::Set { set, .. } => 1 + set.len(),
                _ => 1,
            })
            .sum()
    }

    /// Does the WHOLE value match? `\d{10}` means ten digits, not ten digits
    /// somewhere in there, so the pattern is anchored at both ends whether or
    /// not it says `^` and `$`.
    pub(crate) fn matches(&self, value: &str) -> bool {
        let cps: Vec<char> = value.chars().collect();
        if cps.len() > MAX_MATCH_LENGTH {
            return false;
        }
        let mut walk = Walk::new(&self.states, cps.len());
        let mut current = Vec::new();
        walk.closure(self.start, 0, &mut current);
        for (pos, &c) in cps.iter().enumerate() {
            let mut next = Vec::new();
            walk.generation += 1;
            for &s in &current {
                if let State::Set { set, out } = &self.states[s]
                    && has(set, u32::from(c))
                {
                    walk.closure(*out, pos + 1, &mut next);
                }
            }
            if next.is_empty() {
                return false;
            }
            current = next;
        }
        current
            .iter()
            .any(|&s| matches!(self.states[s], State::Match))
    }
}

/// The epsilon closure, with one `seen` mark per step: a generation counter
/// rather than a fresh set, so a step costs the states it touches.
struct Walk<'p> {
    states: &'p [State],
    len: usize,
    seen: Vec<u32>,
    generation: u32,
}

impl<'p> Walk<'p> {
    fn new(states: &'p [State], len: usize) -> Self {
        Self {
            states,
            len,
            seen: vec![0; states.len()],
            generation: 1,
        }
    }

    /// Follow every epsilon edge from `i` at `pos`, collecting the states that read.
    fn closure(&mut self, i: usize, pos: usize, into: &mut Vec<usize>) {
        let mut stack = vec![i];
        while let Some(s) = stack.pop() {
            let Some(mark) = self.seen.get_mut(s) else {
                continue;
            };
            if *mark == self.generation {
                continue;
            }
            *mark = self.generation;
            match self.states[s] {
                State::Split { a, b } => stack.extend([b, a]),
                State::Start { out } if pos == 0 => stack.push(out),
                State::End { out } if pos == self.len => stack.push(out),
                State::Start { .. } | State::End { .. } => {}
                State::Set { .. } | State::Match => into.push(s),
            }
        }
    }
}

const MAX_CP: u32 = 0x10_ffff;

fn merge(mut ranges: Vec<(u32, u32)>) -> CharSet {
    ranges.sort_by_key(|r| r.0);
    let mut out: CharSet = Vec::with_capacity(ranges.len());
    for (lo, hi) in ranges {
        match out.last_mut() {
            Some(last) if lo <= last.1.saturating_add(1) => last.1 = last.1.max(hi),
            _ => out.push((lo, hi)),
        }
    }
    out
}

/// Everything not in `set`, without the surrogate block: no well-formed string
/// holds a lone surrogate, so leaving them out keeps every port's members equal.
fn complement(set: &[(u32, u32)]) -> CharSet {
    let mut gaps = Vec::new();
    let mut next = 0;
    for &(lo, hi) in set {
        if lo > next {
            gaps.push((next, lo - 1));
        }
        next = hi + 1;
    }
    if next <= MAX_CP {
        gaps.push((next, MAX_CP));
    }
    let mut out = Vec::with_capacity(gaps.len() + 1);
    for (lo, hi) in gaps {
        if hi < 0xd800 || lo > 0xdfff {
            out.push((lo, hi));
        } else {
            if lo < 0xd800 {
                out.push((lo, 0xd7ff));
            }
            if hi > 0xdfff {
                out.push((0xe000, hi));
            }
        }
    }
    out
}

fn has(set: &[(u32, u32)], cp: u32) -> bool {
    set.binary_search_by(|&(lo, hi)| {
        if hi < cp {
            std::cmp::Ordering::Less
        } else if lo > cp {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    })
    .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches(src: &str, value: &str) -> bool {
        match Pattern::compile(src) {
            Ok(p) => p.matches(value),
            Err(why) => panic!("refused {src}: {why}"),
        }
    }

    fn refusal(src: &str) -> String {
        Pattern::compile(src).err().unwrap_or_default()
    }

    #[test]
    fn classes_ranges_edge_hyphens_negation_escapes_inside() {
        assert!(matches("[a-z-]+", "well-known"));
        assert!(!matches("[a-z-]+", "Well"));
        assert!(matches("[^0-9]+", "abc"));
        assert!(!matches("[^0-9]+", "a1"));
        assert!(matches(r"[\d.]+", "3.14"));
        assert!(matches(r"[\]]", "]"));
    }

    #[test]
    fn dot_stops_at_a_line_break() {
        assert!(matches("a.b", "a-b"));
        assert!(!matches("a.b", "a\nb"));
    }

    #[test]
    fn astral_characters_are_one_character() {
        assert!(matches(r"\u{1F600}{2}", "😀😀"));
        assert!(matches(".", "😀"));
    }

    #[test]
    fn alternation_empty_branches_and_groups() {
        assert!(matches("a|", ""));
        assert!(matches("(?:ab|cd){2}", "abcd"));
        assert!(!matches("(?:ab|cd){2}", "abc"));
        assert!(matches("colou?r", "color"));
    }

    #[test]
    fn anchors_mean_what_anchoring_already_does() {
        assert!(matches(r"^SE\d{10}01$", "SE556677889901"));
        assert!(!matches("a^b", "ab"));
    }

    #[test]
    fn counted_repeats() {
        assert!(matches("x{2,3}", "xx"));
        assert!(!matches("x{2,3}", "xxxx"));
        assert!(matches("x{2,}", "xxxxxxx"));
        assert!(matches("x{0}", ""));
    }

    #[test]
    fn a_lazy_marker_changes_nothing_about_a_whole_value_match() {
        assert!(matches("a+?b", "aaab"));
    }

    #[test]
    fn digit_word_and_space_are_the_javascript_classes() {
        assert!(!matches(r"\d", "٣"));
        assert!(!matches(r"\w", "é"));
        assert!(matches(r"\s", "\u{feff}"));
        assert!(!matches(r"\s", "\u{85}"));
    }

    #[test]
    fn every_refusal_names_its_construct() {
        let cases = [
            ("a{", "{n}"),
            ("[abc", "never closed"),
            ("(ab", "never closed"),
            ("ab)", "\")\""),
            ("a**", "repeats a repeat"),
            ("*a", "nothing before it"),
            ("x{101}", "above 100"),
            ("x{3,2}", "minimum above its maximum"),
            ("(?<n>a)", "named groups"),
            ("(?<=a)b", "lookbehind"),
            ("(?=a)", "lookahead"),
            ("(?i)a", "inline flags"),
            (r"\bword", "word boundaries"),
            (r"[\b]", "write \\x08"),
            (r"\1", "backreferences"),
            (r"\p{L}", "property"),
            (r"\cA", "control-letter"),
            (r"\01", "octal"),
            (r"\xZ1", "2 hex digits"),
            (r"\u12", "4 hex digits"),
            (r"\u{110000}", "past the last code point"),
            (r"\u{41", "no closing brace"),
            (r"\q", "not an escape"),
            ("[z-a]", "backwards"),
            (r"[\d-z]", "single character"),
            ("[]", "empty class"),
            ("^*", "cannot be repeated"),
            ("a\\", "lone backslash"),
            ("}", "lone \"}\""),
            ("", "empty"),
        ];
        for (src, needle) in cases {
            let why = refusal(src);
            assert!(why.contains(needle), "{src}: {why}");
        }
        assert!(refusal(&"a".repeat(257)).contains("256"));
    }

    #[test]
    fn counted_repeats_cannot_multiply_the_machine_past_its_cap() {
        assert!(refusal("(?:(?:(?:a{100}){100}){100})").contains("expands past"));
    }

    #[test]
    fn nested_repeats_on_a_hostile_value_stay_linear() {
        let hostile = format!("{}b", "a".repeat(4000));
        assert!(!matches("(a*)*(a+)+(a|aa)+$", &hostile));
    }

    #[test]
    fn a_value_past_the_cut_off_never_matches() {
        assert!(!matches("a*", &"a".repeat(4097)));
        assert!(matches("a*", &"a".repeat(4096)));
    }
}
