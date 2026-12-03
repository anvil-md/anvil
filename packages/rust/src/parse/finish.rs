//! A block's last step: its id, and the checks that need every row.

use crate::flow::Spill;
use crate::model::{Block, BlockId, Kind};
use crate::{a11y, chart, flow, js, live, pick, task};

/// Past this many rows a human stops scanning a list.
const MAX_SCANNED_OPTIONS: usize = 12;

/// Gives the block its id and its whole-block warnings, in the reference's
/// order, so each warning lands where the TypeScript parser puts it.
pub(super) fn finish(mut block: Block, body: &[&str], spill: &Spill) -> Block {
    // `subject=` is the `?` line's alias on a @message; the `?` line wins.
    if block.kind == Kind::Message
        && block.prompt.is_empty()
        && let Some(subject) = block.attr("subject")
    {
        block.prompt = subject.to_owned();
    }
    match block.kind {
        Kind::Chart => chart::finish(&mut block),
        Kind::Flow => flow::finish(&mut block, spill),
        _ => {}
    }
    block.id = Some(match block.attr("id").filter(|id| !id.is_empty()) {
        Some(id) => BlockId::new(id.to_owned(), false),
        None => BlockId::new(derive_id(block.kind, body), true),
    });
    let warnings = problems(&block);
    block.warnings.extend(warnings);
    block
}

/// Everything wrong across the block's rows and attributes.
fn problems(block: &Block) -> Vec<String> {
    let mut out = Vec::new();
    let options = block.options.len();
    if options > MAX_SCANNED_OPTIONS {
        out.push(format!(
            "{options} options is past the point a human scans; use @input"
        ));
    }
    // An authored status that argues with the rows loses to them, loudly.
    if block.kind == Kind::Card {
        out.extend(task::status_conflict(block));
    }
    out.extend(pick::recommend_problem(block));
    out.extend(pick::default_problems(block));
    // Parsed and never drawn is the silent drop §11 forbids.
    let draws_meta = matches!(
        block.kind,
        Kind::Card | Kind::Board | Kind::Message | Kind::Chart | Kind::Flow
    );
    if !block.meta.is_empty() && !draws_meta {
        out.push(format!(
            "+ rows are only drawn on @card, @board and @message, not @{}",
            block.kind.as_str()
        ));
    }
    if !block.prose.is_empty() && block.kind == Kind::Board {
        out.push("@board has no prose body; use a @note beside it".to_owned());
    }
    out.extend(a11y::problems(block));
    out.extend(live::problems(block));
    out
}

/// Content-derived, never positional: streaming reorders blocks, and another
/// client's stamp names this id. FNV-1a over the UTF-16 units of the kind, a
/// newline, and the body with every run of space folded to one.
fn derive_id(kind: Kind, body: &[&str]) -> String {
    fn feed(mut hash: u32, s: &str) -> u32 {
        for unit in s.encode_utf16() {
            hash ^= u32::from(unit);
            hash = hash.wrapping_mul(0x0100_0193);
        }
        hash
    }
    let mut hash = feed(feed(0x811c_9dc5, kind.as_str()), "\n");
    let words = body
        .iter()
        .flat_map(|line| line.split(js::is_space))
        .filter(|word| !word.is_empty());
    for (i, word) in words.enumerate() {
        if i > 0 {
            hash = feed(hash, " ");
        }
        hash = feed(hash, word);
    }
    format!("a{hash:08x}")
}

#[cfg(test)]
mod tests {
    use crate::model::{BlockId, Fence};
    use crate::parse;

    #[test]
    fn derived_ids_match_the_reference_hash_for_hash() {
        // The vectors AnvilKit's DerivedIdTests hold the Swift port to.
        let cases = [
            (
                "@choice\n? Where?\n- prod | Production\n- stage | Staging",
                "ad3815764",
            ),
            (
                "@choice\n# comment\n\n  ? Where?  \n-   prod | Production\n- stage   | Staging",
                "ad3815764",
            ),
            (
                "@scale steps=5\n? Set the dials\n% formal | Formal | Playful | 2",
                "add2366d8",
            ),
            (
                "@note tone=warn\n> Staging shares the **production** database.",
                "a79f490a7",
            ),
            (
                "@gallery render=swatch\n? Which palette?\n- ink | Ink and paper | warm | swatch=#111111,#f5f2ea",
                "ad18fc18a",
            ),
            (
                "@input\n? Tell me — who?\n_ legal* | text | Legal name",
                "a99a7c12b",
            ),
        ];
        for (source, want) in cases {
            let doc = parse(source, Fence::Complete);
            let id = doc.blocks[0].id.as_ref().map(BlockId::as_str);
            assert_eq!(id, Some(want), "{source:?}");
        }
    }
}
