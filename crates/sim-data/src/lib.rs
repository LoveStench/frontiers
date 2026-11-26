//! Loading and validating content definitions (TOML, CSV, Tiled JSON) from `data/`.
//!
//! Stage 1: the content-data hash. Loading and the lint command arrive in Stage 5.

mod content_hash;

pub use content_hash::content_hash;

mod baked {
    include!(concat!(env!("OUT_DIR"), "/content_hash.rs"));
}

/// Hash of `data/` as it was when this binary was built.
pub const CONTENT_HASH: u64 = baked::CONTENT_HASH;

/// Name of the content folder, relative to the repository root.
pub const DATA_DIR: &str = "data";

/// File extensions the content pipeline accepts.
pub const CONTENT_EXTENSIONS: [&str; 3] = ["toml", "csv", "json"];

/// Whether a file name has an extension the content pipeline accepts.
#[must_use]
pub fn is_content_file(file_name: &str) -> bool {
    file_name
        .rsplit_once('.')
        .is_some_and(|(stem, ext)| !stem.is_empty() && CONTENT_EXTENSIONS.contains(&ext))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_hash_baked_matches_data_dir() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        assert_eq!(content_hash(&dir).ok(), Some(CONTENT_HASH));
    }

    #[test]
    fn is_content_file_toml_is_accepted() {
        assert!(is_content_file("goods.toml"));
    }

    #[test]
    fn is_content_file_other_extension_is_rejected() {
        assert!(!is_content_file("notes.md"));
    }

    #[test]
    fn is_content_file_no_extension_is_rejected() {
        assert!(!is_content_file("toml"));
    }

    #[test]
    fn is_content_file_empty_stem_is_rejected() {
        assert!(!is_content_file(".toml"));
    }
}
