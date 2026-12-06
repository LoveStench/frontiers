//! Loading and validating content definitions from `data/` (TOML tables, CSV
//! tables and Tiled JSON ship layouts). Content is baked into the build (`build.rs`);
//! `Content::from_dir` reads the working tree for the lint.

pub mod boarding;
mod content;
mod content_hash;
pub mod contracts;
pub mod crews;
pub mod economy;
mod error;
pub mod factions;
mod files;
pub mod fleets;
pub mod galaxy;
pub mod reputation;
pub mod scenario;
pub mod systems;
pub mod tiled;
pub mod tuning;

pub use content::Content;
pub use content_hash::content_hash;
pub use error::ContentError;
pub use files::{CONTENT_EXTENSIONS, is_content_file};

mod baked {
    include!(concat!(env!("OUT_DIR"), "/content_hash.rs"));
}

/// Hash of `data/` as it was when this binary was built.
pub const CONTENT_HASH: u64 = baked::CONTENT_HASH;

/// Name of the content folder, relative to the repository root.
pub const DATA_DIR: &str = "data";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_hash_baked_matches_data_dir() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        assert_eq!(content_hash(&dir).ok(), Some(CONTENT_HASH));
    }
}
