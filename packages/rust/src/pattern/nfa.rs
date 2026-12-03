//! The AST compiled to a Thompson NFA. A counted repeat is expanded into
//! copies, so the state count is capped: past it the pattern is refused.

use super::CharSet;
use super::read::{Alt, Atom, Term};

/// The NFA may not grow past this many states, however the bounds multiply.
const MAX_STATES: usize = 5000;

/// An edge not yet patched. Never left in a finished machine.
const DANGLING: usize = usize::MAX;

#[derive(Clone, Debug)]
pub(super) enum State {
    /// Reads one code point in `set`.
    Set {
        set: CharSet,
        out: usize,
    },
    /// Two epsilon edges.
    Split {
        a: usize,
        b: usize,
    },
    /// Passes only at the start of the value.
    Start {
        out: usize,
    },
    /// Passes only at the end of the value.
    End {
        out: usize,
    },
    Match,
}

#[derive(Clone, Copy)]
enum Slot {
    Out,
    A,
    B,
}

/// A compiled fragment: where it begins, and the dangling exits still to patch.
struct Frag {
    start: usize,
    outs: Vec<(usize, Slot)>,
}

type Build<T> = Result<T, String>;

/// Compiles the AST; the machine and its start state.
pub(super) fn build(ast: &Alt) -> Build<(Vec<State>, usize)> {
    let mut b = Builder { states: Vec::new() };
    let frag = b.alt(ast)?;
    let accept = b.states.len();
    b.states.push(State::Match);
    b.patch(&frag.outs, accept);
    Ok((b.states, frag.start))
}

struct Builder {
    states: Vec<State>,
}

impl Builder {
    fn add(&mut self, s: State) -> Build<usize> {
        if self.states.len() >= MAX_STATES {
            return Err(
                "the pattern expands past what a field check may hold; lower its repeat bounds"
                    .to_owned(),
            );
        }
        self.states.push(s);
        Ok(self.states.len() - 1)
    }

    fn patch(&mut self, outs: &[(usize, Slot)], to: usize) {
        for &(i, slot) in outs {
            match (self.states.get_mut(i), slot) {
                (
                    Some(State::Set { out, .. } | State::Start { out } | State::End { out }),
                    Slot::Out,
                )
                | (Some(State::Split { a: out, .. }), Slot::A)
                | (Some(State::Split { b: out, .. }), Slot::B) => *out = to,
                _ => {}
            }
        }
    }

    /// An epsilon pass-through, for an empty branch or a `{0}` repeat. Both
    /// edges go wherever the fragment is patched to.
    fn empty(&mut self) -> Build<Frag> {
        let i = self.add(State::Split {
            a: DANGLING,
            b: DANGLING,
        })?;
        Ok(Frag {
            start: i,
            outs: vec![(i, Slot::A), (i, Slot::B)],
        })
    }

    fn alt(&mut self, alt: &Alt) -> Build<Frag> {
        let mut frags = Vec::with_capacity(alt.len());
        for seq in alt {
            frags.push(self.seq(seq)?);
        }
        let mut frags = frags.into_iter();
        let mut acc = match frags.next() {
            Some(first) => first,
            None => self.empty()?,
        };
        for next in frags {
            let s = self.add(State::Split {
                a: acc.start,
                b: next.start,
            })?;
            acc.outs.extend(next.outs);
            acc.start = s;
        }
        Ok(acc)
    }

    fn seq(&mut self, terms: &[Term]) -> Build<Frag> {
        let mut parts = Vec::with_capacity(terms.len());
        for t in terms {
            parts.push(self.term(t)?);
        }
        self.chain(parts)
    }

    /// Patches each fragment's exits into the next one's start.
    fn chain(&mut self, parts: Vec<Frag>) -> Build<Frag> {
        let mut parts = parts.into_iter();
        let Some(mut acc) = parts.next() else {
            return self.empty();
        };
        for next in parts {
            self.patch(&acc.outs, next.start);
            acc.outs = next.outs;
        }
        Ok(acc)
    }

    fn atom(&mut self, a: &Atom) -> Build<Frag> {
        let i = match a {
            Atom::Group(body) => return self.alt(body),
            Atom::Set(set) => self.add(State::Set {
                set: set.clone(),
                out: DANGLING,
            })?,
            Atom::Start => self.add(State::Start { out: DANGLING })?,
            Atom::End => self.add(State::End { out: DANGLING })?,
        };
        Ok(Frag {
            start: i,
            outs: vec![(i, Slot::Out)],
        })
    }

    fn star(&mut self, a: &Atom) -> Build<Frag> {
        let s = self.add(State::Split {
            a: DANGLING,
            b: DANGLING,
        })?;
        let body = self.atom(a)?;
        self.patch(&[(s, Slot::A)], body.start);
        self.patch(&body.outs, s);
        Ok(Frag {
            start: s,
            outs: vec![(s, Slot::B)],
        })
    }

    fn optional(&mut self, a: &Atom) -> Build<Frag> {
        let mut body = self.atom(a)?;
        let s = self.add(State::Split {
            a: body.start,
            b: DANGLING,
        })?;
        body.outs.push((s, Slot::B));
        Ok(Frag {
            start: s,
            outs: body.outs,
        })
    }

    /// `x{n,m}` is n copies of x, then m-n optional ones. Each copy compiles
    /// the atom afresh, so a group's states are never shared between laps.
    fn term(&mut self, t: &Term) -> Build<Frag> {
        if t.min == 1 && t.max == Some(1) {
            return self.atom(&t.atom);
        }
        let mut parts = Vec::new();
        for _ in 0..t.min {
            parts.push(self.atom(&t.atom)?);
        }
        match t.max {
            None => parts.push(self.star(&t.atom)?),
            Some(max) => {
                for _ in t.min..max {
                    parts.push(self.optional(&t.atom)?);
                }
            }
        }
        self.chain(parts)
    }
}
