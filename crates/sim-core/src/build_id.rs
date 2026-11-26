//! Identity of a build: game version plus content-data hash. Seeds and saves
//! carry it and are refused when it does not match (DESIGN.md §16).

/// The game version, from the workspace `Cargo.toml`.
pub const GAME_VERSION: &str = env!("CARGO_PKG_VERSION");

/// What a seed or save must match to be accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildId {
    /// Game version string, e.g. `0.0.0`.
    pub version: String,
    /// Hash of the content data in `data/` (computed by `sim-data`).
    pub content_hash: u64,
}

impl BuildId {
    /// This build, with the given content hash.
    #[must_use]
    pub fn current(content_hash: u64) -> Self {
        Self {
            version: GAME_VERSION.to_owned(),
            content_hash,
        }
    }

    /// The 32-bit short form of the content hash that seeds carry.
    #[must_use]
    pub fn short_content_hash(&self) -> u32 {
        // Upper and lower halves folded together; truncation intended.
        #[allow(clippy::cast_possible_truncation)]
        let short = ((self.content_hash >> 32) ^ self.content_hash) as u32;
        short
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_id_current_uses_workspace_version() {
        assert_eq!(BuildId::current(0).version, "0.0.0");
    }

    #[test]
    fn build_id_short_hash_folds_both_halves() {
        let id = BuildId::current(0x0000_0001_0000_0002);
        assert_eq!(id.short_content_hash(), 3);
    }
}
