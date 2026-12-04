//! What must stay linear in its input, measured as a ratio: the same work at
//! n and at 4n, on the same machine, moments apart, the fastest of several
//! runs each. Linear work takes about 4x as long, quadratic about 16x; the
//! test fails past 9x. It names no duration (RS-TEST-3): a slow or loaded
//! machine slows both sizes alike.

use std::time::{Duration, Instant};

use anvil_md::{Block, Fence, parse};

fn fastest(work: impl Fn()) -> Duration {
    (0..5)
        .map(|_| {
            let start = Instant::now();
            work();
            start.elapsed()
        })
        .min()
        .unwrap_or_default()
}

/// Fails when `work` over 4n is more than 9x `work` over n.
fn grows_linearly<T>(n: usize, input: impl Fn(usize) -> T, work: impl Fn(&T)) {
    let (small, large) = (input(n), input(4 * n));
    let ratio =
        fastest(|| work(&large)).as_secs_f64() / fastest(|| work(&small)).as_secs_f64().max(1e-9);
    assert!(ratio < 9.0, "4x the input took {ratio:.1}x as long");
}

/// A stat chart with n header attributes and n rows, each with a `was=`.
fn long_header(n: usize) -> Block {
    let attrs: String = (0..n).map(|i| format!(" k{i}=v")).collect();
    let rows: String = (0..n).map(|i| format!("\n- L | {i} | was=1")).collect();
    let source = format!("@chart id=c render=stat{attrs}{rows}");
    parse(&source, Fence::Complete).blocks.remove(0)
}

/// What a renderer reads per row: each is one attribute lookup, which a
/// header of n attributes must not make n steps long.
#[test]
fn a_long_header_costs_each_row_one_lookup_not_a_scan() {
    grows_linearly(3000, long_header, |block| {
        for datum in &block.data {
            let _ = block.delta(datum);
            let _ = (block.is_multi(), block.steps(), block.pick_bounds());
            let _ = block.live_source();
        }
    });
}
