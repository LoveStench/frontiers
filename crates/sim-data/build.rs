//! Bakes the content-data hash of `data/` into the build, so every binary
//! (game, runner, tests) carries the hash of the data it was built with.

use std::path::Path;

#[path = "src/content_hash.rs"]
#[allow(dead_code)]
mod content_hash;

fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|e| panic!("{e}"));
    let data_dir = Path::new(&manifest).join("../../data");
    println!("cargo::rerun-if-changed={}", data_dir.display());
    let hash = content_hash::content_hash(&data_dir)
        .unwrap_or_else(|e| panic!("cannot hash {}: {e}", data_dir.display()));
    let out_dir = std::env::var("OUT_DIR").unwrap_or_else(|e| panic!("{e}"));
    let out = Path::new(&out_dir).join("content_hash.rs");
    std::fs::write(
        &out,
        format!("pub const CONTENT_HASH: u64 = {hash:#018X};\n"),
    )
    .unwrap_or_else(|e| panic!("cannot write {}: {e}", out.display()));
}
