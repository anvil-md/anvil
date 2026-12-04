//! ANVIL, the language for asking a human inside an agent transcript: a
//! fence of `@choice`, `@input`, `@scale` and their kind, parsed into a
//! document model, and the stamp a client sends back once a human answers.
//!
//! A Rust port of the reference parser, `@anvil-md/parser` (SPEC §14), held
//! to the language-neutral conformance corpus. A derived block id is the
//! reference's, hash for hash, so a stamp written here names the same block
//! a TypeScript or Swift client would.
//!
//! [`parse`] is total: it never fails and never panics, whatever the text, so
//! a half-streamed fence draws as far as it got ([`Fence::Partial`]).
//!
//! ```
//! use anvil_md::{Answer, Fence, StampOptions, parse};
//!
//! let doc = parse(
//!     "@choice id=env\n? Deploy where?\n- prod | Production\n- stage | Staging",
//!     Fence::Complete,
//! );
//! let block = &doc.blocks[0];
//! assert_eq!(block.prompt, "Deploy where?");
//!
//! let stamp = block.stamp(&Answer::Pick(vec!["prod".to_owned()]), &StampOptions::new().body(""))?;
//! assert_eq!(
//!     stamp.to_xml(),
//!     "<stamp block=\"env\" kind=\"choice\" value=\"prod\" label=\"Production\">\n</stamp>",
//! );
//! # Ok::<(), anvil_md::Refusal>(())
//! ```
//!
//! # How large a fence
//!
//! A [`Doc`] holds every row as its own value, so a parse's peak memory is a
//! multiple of its input, and the shortest rows cost the most per byte:
//!
//! | Input | Peak memory |
//! |---|---|
//! | A `values=` series of one-digit numbers, the worst shape | 70 to 80x: 32 MB peaked at 2.2 GB |
//! | Short `-` rows on a @choice or a @chart | 25 to 45x |
//! | Rows with labels and notes | 10 to 20x |
//! | Prose, flows | 2 to 7x |
//!
//! A fence written for a human to read is kilobytes, and anything under
//! 0.5 MB peaks at about 40 MB or less. A host that parses fences from
//! anywhere caps their length before it calls [`parse`].

mod a11y;
mod allow;
mod cells;
mod chart;
mod check;
mod first;
mod flow;
mod header;
mod js;
mod live;
mod model;
mod name;
mod parse;
mod pattern;
mod pick;
mod row;
mod stamp;
mod task;

pub use a11y::{A11y, Live};
pub use allow::{safe_color, safe_font, safe_url};
pub use chart::{Delta, Direction, Domain, Tone};
pub use check::{Bound, Checks, FieldError, Reason};
pub use flow::{FlowEdge, FlowLayout};
pub use live::{Json, LiveRows, LiveSource};
pub use model::{Attr, Attrs, Block, BlockId, Doc, Fence, Kind};
pub use name::UnknownName;
pub use parse::parse;
pub use row::{
    Better, Datum, Dial, Edge, Field, FieldType, Node, OptionRow, Rollup, Shape, Task, TaskState,
    Was,
};
pub use stamp::{
    Answer, Refusal, RefusalCode, STAMP_MASK, Stamp, StampElement, StampOptions, StampTag, Turn,
    read_stamps, read_turn,
};
pub use task::Progress;

/// The README's example compiles and runs as a doctest (RS-TEST-5).
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
