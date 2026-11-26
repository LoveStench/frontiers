//! Finding content files under `data/`. Std-only so `build.rs` can include it.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Extensions of files the content loader reads. Other files in `data/`
/// (Tiled tilesets, images) are editing aids: hashed, not loaded.
pub const CONTENT_EXTENSIONS: [&str; 4] = ["toml", "csv", "json", "tmj"];

/// Whether a file name has an extension the content loader reads.
#[must_use]
pub fn is_content_file(file_name: &str) -> bool {
    file_name
        .rsplit_once('.')
        .is_some_and(|(stem, ext)| !stem.is_empty() && CONTENT_EXTENSIONS.contains(&ext))
}

/// `(path under dir with '/' separators, full path)` of every content file,
/// sorted by path. Dotfiles and dot-directories are skipped.
pub fn content_paths(dir: &Path) -> io::Result<Vec<(String, PathBuf)>> {
    let mut out = Vec::new();
    if dir.exists() {
        walk(dir, "", &mut out)?;
    }
    out.sort();
    Ok(out)
}

/// Reads every content file under `dir` as text.
pub fn read_content_files(dir: &Path) -> io::Result<Vec<(String, String)>> {
    content_paths(dir)?
        .into_iter()
        .map(|(relative, path)| Ok((relative, fs::read_to_string(path)?)))
        .collect()
}

fn walk(dir: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_owned();
        if name.starts_with('.') {
            continue;
        }
        let relative = format!("{prefix}{name}");
        if path.is_dir() {
            walk(&path, &format!("{relative}/"), out)?;
        } else if is_content_file(&name) {
            out.push((relative, path));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_content_file_toml_is_accepted() {
        assert!(is_content_file("goods.toml"));
    }

    #[test]
    fn is_content_file_tiled_map_is_accepted() {
        assert!(is_content_file("skiff.tmj"));
    }

    #[test]
    fn is_content_file_tileset_and_image_are_not() {
        assert!(!is_content_file("ship_tiles.tsj"));
        assert!(!is_content_file("ship_tiles.png"));
    }

    #[test]
    fn is_content_file_no_extension_is_rejected() {
        assert!(!is_content_file("toml"));
    }

    #[test]
    fn is_content_file_empty_stem_is_rejected() {
        assert!(!is_content_file(".toml"));
    }

    #[test]
    fn content_paths_real_data_uses_forward_slashes() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let paths = content_paths(&dir).unwrap_or_else(|e| panic!("{e}"));
        assert!(paths.iter().any(|(p, _)| p == "ships/skiff.tmj"));
        assert!(paths.iter().all(|(p, _)| !p.contains('\\')));
    }
}
