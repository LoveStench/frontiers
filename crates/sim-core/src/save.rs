//! Save files (DESIGN.md §16): a header with magic, format version, game
//! version and content hash, then the full sim state, encoded with postcard.
//! Pre-release policy: any other game version or format is refused.

use serde::{Deserialize, Serialize};

use crate::build_id::BuildId;
use crate::sim::Sim;

/// Save layout version. Bump when the header or state encoding changes.
pub const SAVE_FORMAT_VERSION: u32 = 1;
const MAGIC: [u8; 4] = *b"FRSV";

#[derive(Debug, Serialize, Deserialize)]
struct Header {
    magic: [u8; 4],
    format: u32,
    game_version: String,
    content_hash: u64,
}

/// Why a save was refused. Each variant has a player-readable message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    NotASave,
    OtherFormat { found: u32, supported: u32 },
    OtherVersion { found: String, expected: String },
    OtherContent,
    Corrupt(String),
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SaveError::NotASave => write!(f, "That file is not a Frontiers save."),
            SaveError::OtherFormat { found, supported } => write!(
                f,
                "Save format {found} is not supported (this version reads format {supported})."
            ),
            SaveError::OtherVersion { found, expected } => write!(
                f,
                "This save is from version {found}; you are running {expected}. Saves are not carried across versions before release."
            ),
            SaveError::OtherContent => write!(f, "This save was made with different game data."),
            SaveError::Corrupt(detail) => {
                write!(f, "The save is damaged and cannot be read ({detail}).")
            }
        }
    }
}

impl std::error::Error for SaveError {}

/// Encodes the sim as save-file bytes for this build.
pub fn encode(sim: &Sim, build: &BuildId) -> Result<Vec<u8>, SaveError> {
    let header = Header {
        magic: MAGIC,
        format: SAVE_FORMAT_VERSION,
        game_version: build.version.clone(),
        content_hash: build.content_hash,
    };
    let mut bytes = postcard::to_stdvec(&header).map_err(corrupt)?;
    bytes.extend(postcard::to_stdvec(sim).map_err(corrupt)?);
    Ok(bytes)
}

/// Decodes save-file bytes, refusing them unless they match this build.
pub fn decode(bytes: &[u8], build: &BuildId) -> Result<Sim, SaveError> {
    if bytes.len() < MAGIC.len() || bytes[..MAGIC.len()] != MAGIC {
        return Err(SaveError::NotASave);
    }
    let (header, rest) = postcard::take_from_bytes::<Header>(bytes).map_err(corrupt)?;
    check_header(&header, build)?;
    let sim: Sim = postcard::from_bytes(rest).map_err(corrupt)?;
    sim.config()
        .validate()
        .map_err(|e| SaveError::Corrupt(e.to_string()))?;
    Ok(sim)
}

fn check_header(header: &Header, build: &BuildId) -> Result<(), SaveError> {
    if header.format != SAVE_FORMAT_VERSION {
        return Err(SaveError::OtherFormat {
            found: header.format,
            supported: SAVE_FORMAT_VERSION,
        });
    }
    if header.game_version != build.version {
        return Err(SaveError::OtherVersion {
            found: header.game_version.clone(),
            expected: build.version.clone(),
        });
    }
    if header.content_hash != build.content_hash {
        return Err(SaveError::OtherContent);
    }
    Ok(())
}

// Taking the error by value keeps `map_err(corrupt)` short.
#[allow(clippy::needless_pass_by_value)]
fn corrupt(e: postcard::Error) -> SaveError {
    SaveError::Corrupt(e.to_string())
}

#[cfg(test)]
mod tests;
