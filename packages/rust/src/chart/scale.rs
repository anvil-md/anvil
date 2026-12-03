//! The range a chart is drawn against, and a row's change from its `was=`:
//! the numbers a renderer draws, computed, never authored (§4.16.2, §4.16.5).

use super::{extent, number_attr};
use crate::js;
use crate::model::Block;
use crate::row::{Better, Datum};

/// The range a chart is drawn against (§4.16.2).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Domain {
    /// The bottom: zero, unless negative data or `min=` moved it.
    pub floor: f64,
    /// The top: the largest datum, unless `max=` or `goal=` raised it.
    pub top: f64,
    /// Where zero sits across the range, 0-100: the baseline a bar grows from.
    pub zero_pct: f64,
    /// True when `max=` set the top rather than the data.
    pub authored_top: bool,
    /// True when `min=` lifted the floor off zero. A renderer must say so where
    /// the reader can see it: an unlabeled truncated axis is the oldest
    /// deception in the subject.
    pub authored_floor: bool,
}

/// A row's change from its `was=`, computed (§4.16.5). Never authored, for the
/// reason there is no `progress=`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Delta {
    /// `value - was`, in the value's own units.
    pub diff: f64,
    /// `diff` as a share of `|was|`, on a 0-100 scale; `None` when `was` is zero.
    pub pct: Option<f64>,
    /// Which way the number moved.
    pub direction: Direction,
    /// Good or bad only when somebody said which way is better; never guessed.
    pub tone: Tone,
}

/// Which way a number moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    /// It went up.
    Up,
    /// It went down.
    Down,
    /// It did not move.
    Flat,
}

impl Direction {
    /// The direction's name, as the reference spells it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
            Self::Flat => "flat",
        }
    }
}

/// Whether a change is good news.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tone {
    /// It moved the way `better=` says is good.
    Good,
    /// It moved the other way.
    Bad,
    /// Flat, or nobody said which way is better.
    Neutral,
}

impl Tone {
    /// The tone's name, as the reference spells it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Good => "good",
            Self::Bad => "bad",
            Self::Neutral => "neutral",
        }
    }
}

impl Block {
    /// The range this chart's rows are drawn against (§4.16.2).
    ///
    /// The floor is zero, so a bar's length is its magnitude; negative data
    /// lowers it to reach the data. `min=` may lift it and `max=` raise the
    /// top, but neither may exclude a value: a bound that would is moved just
    /// far enough to contain it, and the parse has already warned. `goal=`
    /// extends the range, because a target off screen is not a target.
    #[must_use]
    pub fn domain(&self) -> Domain {
        let goal = number_attr(self, "goal");
        let (lowest, highest) = extent(self.data.iter().map(|d| d.value).chain(goal));
        let authored_min = number_attr(self, "min");
        let authored_max = number_attr(self, "max");
        let floor = match authored_min {
            Some(min) => js::min(min, lowest),
            None => js::min(lowest, 0.0),
        };
        let mut top = authored_max.map_or(highest, |max| js::max(max, highest));
        // A flat series still needs a span, or every position divides by zero.
        if top <= floor {
            top = floor + 1.0;
        }
        let span = top - floor;
        Domain {
            floor,
            top,
            zero_pct: js::min(100.0, js::max(0.0, (0.0 - floor) / span * 100.0)),
            authored_top: authored_max.is_some() && top > highest,
            authored_floor: authored_min.is_some() && floor != 0.0,
        }
    }

    /// The change a `render=stat` tile prints for `datum`, or `None` when the
    /// row has no `was=`. The verdict is only ever the author's: the row's
    /// `better=`, else the block's.
    #[must_use]
    pub fn delta(&self, datum: &Datum) -> Option<Delta> {
        let was = datum.was.as_ref()?.value;
        let diff = datum.value - was;
        let direction = if diff > 0.0 {
            Direction::Up
        } else if diff < 0.0 {
            Direction::Down
        } else {
            Direction::Flat
        };
        let better = datum
            .better
            .or_else(|| self.attr("better").and_then(Better::read));
        let tone = match (direction, better) {
            (Direction::Flat, _) | (_, None) => Tone::Neutral,
            (Direction::Up, Some(Better::Up)) | (Direction::Down, Some(Better::Down)) => Tone::Good,
            _ => Tone::Bad,
        };
        Some(Delta {
            diff,
            pct: (was != 0.0).then(|| diff / was.abs() * 100.0),
            direction,
            tone,
        })
    }
}
