//! The conformance corpus every suite reads: the repository's
//! `packages/conformance/corpus.json`, or the file `ANVIL_CORPUS` names, so
//! the crate can be held to a corpus on a branch that has not landed yet:
//!
//! ```sh
//! ANVIL_CORPUS=/path/to/other/packages/conformance/corpus.json cargo test
//! ```

use std::path::PathBuf;

use serde_json::Value;

/// The corpus, parsed. Panics, naming the file, when it cannot be read.
pub(crate) fn corpus() -> Value {
    let path = std::env::var_os("ANVIL_CORPUS").map_or_else(
        || {
            PathBuf::from(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../conformance/corpus.json"
            ))
        },
        PathBuf::from,
    );
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read the corpus at {}: {e}", path.display()));
    serde_json::from_str(&text).expect("corpus.json is JSON")
}
