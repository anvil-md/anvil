//! Recursive descent over a pattern's code points, into the AST `nfa` compiles.
//! Every refusal names the construct, because "invalid pattern" tells an agent
//! nothing it can fix.

mod escape;

use self::escape::{dot, single};
use super::CharSet;

/// The largest `{n}` / `{n,m}` bound. Counted repeats are expanded into states.
const MAX_PATTERN_BOUND: u64 = 100;

pub(super) enum Atom {
    Set(CharSet),
    Group(Alt),
    Start,
    End,
}

pub(super) struct Term {
    pub(super) atom: Atom,
    pub(super) min: u32,
    /// `None` for an unbounded repeat.
    pub(super) max: Option<u32>,
}

/// Branches of a disjunction, each a sequence of terms.
pub(super) type Alt = Vec<Vec<Term>>;

type Read<T> = Result<T, String>;

pub(super) struct Reader<'p> {
    cps: &'p [char],
    i: usize,
}

impl<'p> Reader<'p> {
    pub(super) const fn new(cps: &'p [char]) -> Self {
        Self { cps, i: 0 }
    }

    fn peek(&self) -> Option<char> {
        self.cps.get(self.i).copied()
    }

    fn take(&mut self) -> Option<char> {
        let c = self.peek();
        self.i += 1;
        c
    }

    fn done(&self) -> bool {
        self.i >= self.cps.len()
    }

    pub(super) fn parse(mut self) -> Read<Alt> {
        let alt = self.alternation()?;
        match self.peek() {
            None => Ok(alt),
            Some(')') => Err("a \")\" with no \"(\" before it".to_owned()),
            Some(c) => Err(format!("unexpected \"{c}\"")),
        }
    }

    fn alternation(&mut self) -> Read<Alt> {
        let mut branches = vec![self.sequence()?];
        while self.peek() == Some('|') {
            self.take();
            branches.push(self.sequence()?);
        }
        Ok(branches)
    }

    fn sequence(&mut self) -> Read<Vec<Term>> {
        let mut terms = Vec::new();
        while !self.done() && self.peek() != Some('|') && self.peek() != Some(')') {
            let atom = self.atom()?;
            let mut term = Term {
                atom,
                min: 1,
                max: Some(1),
            };
            self.quantifier(&mut term)?;
            terms.push(term);
        }
        Ok(terms)
    }

    fn quantifier(&mut self, term: &mut Term) -> Read<()> {
        let c = self.peek();
        let (min, max) = match c {
            Some('*') => (0, None),
            Some('+') => (1, None),
            Some('?') => (0, Some(1)),
            Some('{') => self.braces()?.ok_or_else(|| {
                "a \"{\" that is not a {n}, {n,} or {n,m} repeat; write \\{ for a literal brace"
                    .to_owned()
            })?,
            _ => return Ok(()),
        };
        if c != Some('{') {
            self.take();
        }
        if matches!(term.atom, Atom::Start | Atom::End) {
            return Err("\"^\" and \"$\" cannot be repeated".to_owned());
        }
        term.min = min;
        term.max = max;
        // A lazy `?` changes which match a backtracking engine finds first. This
        // engine only answers "does the whole value match", so it is accepted
        // and means nothing, and an agent's habit does not cost it the check.
        if self.peek() == Some('?') {
            self.take();
        }
        match self.peek() {
            Some(next @ ('*' | '+' | '?' | '{')) => Err(format!(
                "\"{next}\" repeats a repeat; wrap the first one in (?: ) if that is what you mean"
            )),
            _ => Ok(()),
        }
    }

    fn digits(&mut self) -> String {
        let mut s = String::new();
        while let Some(c) = self.peek().filter(char::is_ascii_digit) {
            s.push(c);
            self.i += 1;
        }
        s
    }

    /// `{n}`, `{n,}`, `{n,m}`. `None`, consuming nothing, when it is not one.
    fn braces(&mut self) -> Read<Option<(u32, Option<u32>)>> {
        let start = self.i;
        self.take();
        let lo = self.digits();
        if lo.is_empty() {
            self.i = start;
            return Ok(None);
        }
        let hi = if self.peek() == Some(',') {
            self.take();
            self.digits()
        } else {
            lo.clone()
        };
        if self.peek() != Some('}') {
            self.i = start;
            return Ok(None);
        }
        self.take();
        // Too many digits for a u64 is past the bound as surely as 101 is.
        let read = |s: &str| s.parse::<u64>().unwrap_or(u64::MAX);
        let min = read(&lo);
        let max = (!hi.is_empty()).then(|| read(&hi));
        if min > MAX_PATTERN_BOUND || max.is_some_and(|m| m > MAX_PATTERN_BOUND) {
            return Err(format!(
                "a repeat bound above {MAX_PATTERN_BOUND}; a field check never needs one"
            ));
        }
        if let Some(max) = max
            && min > max
        {
            return Err(format!("{{{min},{max}}} has a minimum above its maximum"));
        }
        // Both are at most MAX_PATTERN_BOUND here, so they fit.
        let narrow = |n: u64| u32::try_from(n).unwrap_or(u32::MAX);
        Ok(Some((narrow(min), max.map(narrow))))
    }

    fn atom(&mut self) -> Read<Atom> {
        let Some(c) = self.take() else {
            return Err("a pattern cannot end here".to_owned());
        };
        Ok(match c {
            '.' => Atom::Set(dot()),
            '^' => Atom::Start,
            '$' => Atom::End,
            '[' => Atom::Set(self.class()?),
            '(' => self.group()?,
            '\\' => Atom::Set(self.escape(false)?),
            '*' | '+' | '?' => return Err(format!("\"{c}\" has nothing before it to repeat")),
            '{' => {
                return Err(
                    "a \"{\" with nothing to repeat; write \\{ for a literal brace".to_owned(),
                );
            }
            '}' | ']' => {
                return Err(format!(
                    "a lone \"{c}\"; write \\{c} for the literal character"
                ));
            }
            _ => Atom::Set(single(u32::from(c))),
        })
    }

    fn group(&mut self) -> Read<Atom> {
        if self.peek() == Some('?') {
            self.take();
            match self.take() {
                Some(':') => {}
                Some('=' | '!') => return Err("lookahead is not in the dialect".to_owned()),
                Some('<') => {
                    return Err(match self.peek() {
                        Some('=' | '!') => "lookbehind is not in the dialect",
                        _ => "named groups are not in the dialect",
                    }
                    .to_owned());
                }
                _ => return Err("inline flags are not in the dialect".to_owned()),
            }
        }
        let body = self.alternation()?;
        if self.take() != Some(')') {
            return Err("a \"(\" that is never closed".to_owned());
        }
        Ok(Atom::Group(body))
    }
}
