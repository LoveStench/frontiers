//! Bakes `data/` into the build: the content-data hash of every file, and the
//! text of every content file, so shipped binaries carry the exact data they
//! were built with (DESIGN.md §16; content is not read from disk at runtime).

use std::fmt::Write as _;
use std::path::Path;

#[path = "src/content_hash.rs"]
#[allow(dead_code)]
mod content_hash;

#[path = "src/files.rs"]
#[allow(dead_code)]
mod files;

fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|e| panic!("{e}"));
    let data_dir = Path::new(&manifest).join("../../data");
    println!("cargo::rerun-if-changed={}", data_dir.display());
    let out_dir = std::env::var("OUT_DIR").unwrap_or_else(|e| panic!("{e}"));

    let hash = content_hash::content_hash(&data_dir)
        .unwrap_or_else(|e| panic!("cannot hash {}: {e}", data_dir.display()));
    write(
        &out_dir,
        "content_hash.rs",
        &format!("pub const CONTENT_HASH: u64 = {hash:#018X};\n"),
    );

    let paths = files::content_paths(&data_dir)
        .unwrap_or_else(|e| panic!("cannot list {}: {e}", data_dir.display()));
    let mut source = String::from("pub static FILES: &[(&str, &str)] = &[\n");
    for (relative, path) in paths {
        let absolute = path.canonicalize().unwrap_or(path);
        let _ = writeln!(
            source,
            "    ({relative:?}, include_str!({:?})),",
            absolute.display().to_string()
        );
    }
    source.push_str("];\n");
    write(&out_dir, "embedded_files.rs", &source);
}

fn write(out_dir: &str, name: &str, contents: &str) {
    let out = Path::new(out_dir).join(name);
    std::fs::write(&out, contents)
        .unwrap_or_else(|e| panic!("cannot write {}: {e}", out.display()));
}
