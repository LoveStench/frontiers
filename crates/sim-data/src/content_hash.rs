//! Content-data hash over `data/` (DESIGN.md §16: seeds and saves carry it).
//!
//! Std-only so `build.rs` can include this file and bake the hash into the
//! build. Files are visited in sorted path order; CRLF is read as LF so a
//! Windows checkout hashes the same as a Linux one. Dotfiles are skipped.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01B3;

/// FNV-1a 64 accumulator.
struct Fnv(u64);

impl Fnv {
    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(PRIME);
        }
    }
}

/// Hash of every non-dot file under `dir`. A missing directory hashes as empty.
pub fn content_hash(dir: &Path) -> io::Result<u64> {
    let mut files = Vec::new();
    if dir.exists() {
        collect_files(dir, dir, &mut files)?;
    }
    files.sort();
    let mut h = Fnv(OFFSET_BASIS);
    for (relative, path) in &files {
        h.write(relative.as_bytes());
        h.write(&[0]);
        let bytes = normalise_line_endings(&fs::read(path)?);
        h.write(&(bytes.len() as u64).to_le_bytes());
        h.write(&bytes);
    }
    Ok(h.0)
}

/// Collects `(relative path with '/' separators, full path)` for each file.
fn collect_files(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            collect_files(root, &path, out)?;
        } else {
            out.push((relative_path(root, &path), path));
        }
    }
    Ok(())
}

fn relative_path(root: &Path, path: &Path) -> String {
    let relative = path.strip_prefix(root).unwrap_or(path);
    relative
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// Replaces each CRLF with LF.
fn normalise_line_endings(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\r' && bytes.get(i + 1) == Some(&b'\n') {
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh scratch directory under the system temp dir, removed when dropped.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("frontiers-content-hash-{name}"));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
            Self(dir)
        }

        fn write(&self, relative: &str, contents: &[u8]) {
            let path = self.0.join(relative);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).unwrap_or_else(|e| panic!("{e}"));
            }
            fs::write(path, contents).unwrap_or_else(|e| panic!("{e}"));
        }

        fn hash(&self) -> u64 {
            content_hash(&self.0).unwrap_or_else(|e| panic!("{e}"))
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn content_hash_missing_dir_is_empty_hash() {
        let missing = Path::new("this/does/not/exist");
        assert_eq!(content_hash(missing).ok(), Some(OFFSET_BASIS));
    }

    #[test]
    fn content_hash_crlf_equals_lf() {
        let (a, b) = (Scratch::new("crlf-a"), Scratch::new("crlf-b"));
        a.write("goods.toml", b"a = 1\r\nb = 2\r\n");
        b.write("goods.toml", b"a = 1\nb = 2\n");
        assert_eq!(a.hash(), b.hash());
    }

    #[test]
    fn content_hash_changes_with_contents() {
        let (a, b) = (Scratch::new("contents-a"), Scratch::new("contents-b"));
        a.write("goods.toml", b"a = 1\n");
        b.write("goods.toml", b"a = 2\n");
        assert_ne!(a.hash(), b.hash());
    }

    #[test]
    fn content_hash_changes_with_file_name() {
        let (a, b) = (Scratch::new("name-a"), Scratch::new("name-b"));
        a.write("goods.toml", b"x");
        b.write("wares.toml", b"x");
        assert_ne!(a.hash(), b.hash());
    }

    #[test]
    fn content_hash_ignores_dotfiles() {
        let (a, b) = (Scratch::new("dot-a"), Scratch::new("dot-b"));
        a.write("goods.toml", b"x");
        b.write("goods.toml", b"x");
        b.write(".gitkeep", b"");
        assert_eq!(a.hash(), b.hash());
    }

    #[test]
    fn content_hash_includes_subfolders() {
        let (a, b) = (Scratch::new("sub-a"), Scratch::new("sub-b"));
        a.write("ships/skiff.json", b"{}");
        b.write("ships/other.json", b"{}");
        assert_ne!(a.hash(), b.hash());
    }

    #[test]
    fn normalise_line_endings_keeps_lone_cr() {
        assert_eq!(normalise_line_endings(b"a\rb\r\n"), b"a\rb\n");
    }
}
