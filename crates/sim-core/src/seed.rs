//! Shareable seed strings (DESIGN.md §16).
//!
//! Format: `F2-<version>-<content hash, 8 hex>-<config, 5 groups of 4>-<check>`,
//! e.g. `F2-0.0.0-1A2B3C4D-0000-0000-0007-8006-0000-3C`. The config groups are
//! Crockford base32 (no I, L, O, U; those letters are read as 1, 1 and 0).

use crate::build_id::BuildId;
use crate::config::{ConfigError, GenConfig};
use crate::hash::StateHasher;

/// Seed string format tag. Bump when the layout or the config fields change.
pub const SEED_FORMAT: &str = "F2";
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const CONFIG_BYTES: usize = 12;
const CONFIG_SYMBOLS: usize = 20;
const GROUP: usize = 4;
const PARTS: usize = 4 + CONFIG_SYMBOLS / GROUP;

/// Why a seed string was refused. Each variant has a player-readable message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeedError {
    Malformed,
    Checksum,
    UnknownFormat(String),
    OtherVersion { found: String, expected: String },
    OtherContent { found: u32, expected: u32 },
    BadConfig(ConfigError),
}

impl std::fmt::Display for SeedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SeedError::Malformed => write!(
                f,
                "That is not a seed. Seeds look like F2-0.0.0-1A2B3C4D-XXXX-XXXX-XXXX-XXXX-XXXX-XX."
            ),
            SeedError::Checksum => {
                write!(f, "The seed has a typo: its check characters do not match.")
            }
            SeedError::UnknownFormat(tag) => {
                write!(f, "Seed format {tag} is not supported by this version.")
            }
            SeedError::OtherVersion { found, expected } => write!(
                f,
                "This seed is from version {found}; you are running {expected}. Galaxies are not reproducible across versions."
            ),
            SeedError::OtherContent { found, expected } => write!(
                f,
                "This seed was made with different game data ({found:08X}, yours is {expected:08X})."
            ),
            SeedError::BadConfig(e) => write!(f, "The seed describes an invalid galaxy: {e}."),
        }
    }
}

impl std::error::Error for SeedError {}

/// Encodes a config as a seed string for this build.
#[must_use]
pub fn encode(config: &GenConfig, build: &BuildId) -> String {
    let symbols = to_base32(&config_bytes(config));
    let groups: Vec<&str> = symbols
        .as_bytes()
        .chunks(GROUP)
        .map(|c| std::str::from_utf8(c).unwrap_or_default())
        .collect();
    let body = format!(
        "{SEED_FORMAT}-{}-{:08X}-{}",
        build.version,
        build.short_content_hash(),
        groups.join("-")
    );
    let check = checksum(&body);
    format!("{body}-{check}")
}

/// Decodes a seed string, refusing it unless it matches this build.
pub fn decode(seed: &str, build: &BuildId) -> Result<GenConfig, SeedError> {
    let cleaned: String = seed.trim().to_ascii_uppercase().replace(' ', "");
    let parts: Vec<&str> = cleaned.split('-').collect();
    if parts.len() != PARTS {
        return Err(SeedError::Malformed);
    }
    let (body_parts, check) = parts.split_at(PARTS - 1);
    let body = normalise_body(body_parts);
    if checksum(&body) != normalise(check[0]) {
        return Err(SeedError::Checksum);
    }
    check_identity(&parts, build)?;
    let symbols: String = parts[3..PARTS - 1].concat();
    let bytes = from_base32(&normalise(&symbols)).ok_or(SeedError::Malformed)?;
    if bytes[CONFIG_BYTES - 1] != 0 {
        return Err(SeedError::Malformed);
    }
    let config = config_from_bytes(&bytes);
    config.validate().map_err(SeedError::BadConfig)?;
    Ok(config)
}

fn check_identity(parts: &[&str], build: &BuildId) -> Result<(), SeedError> {
    if parts[0] != SEED_FORMAT {
        return Err(SeedError::UnknownFormat(parts[0].to_owned()));
    }
    if parts[1] != build.version.to_ascii_uppercase() {
        return Err(SeedError::OtherVersion {
            found: parts[1].to_owned(),
            expected: build.version.clone(),
        });
    }
    let found = u32::from_str_radix(parts[2], 16).map_err(|_| SeedError::Malformed)?;
    if found != build.short_content_hash() {
        return Err(SeedError::OtherContent {
            found,
            expected: build.short_content_hash(),
        });
    }
    Ok(())
}

/// Rebuilds the canonical body: identity parts as typed, config groups normalised.
fn normalise_body(body_parts: &[&str]) -> String {
    let groups: Vec<String> = body_parts[3..].iter().map(|g| normalise(g)).collect();
    format!(
        "{}-{}-{}-{}",
        body_parts[0],
        body_parts[1],
        body_parts[2],
        groups.join("-")
    )
}

/// Applies Crockford's aliases: O -> 0, I/L -> 1.
fn normalise(symbols: &str) -> String {
    symbols
        .chars()
        .map(|c| match c {
            'O' => '0',
            'I' | 'L' => '1',
            other => other,
        })
        .collect()
}

/// Two base32 symbols (10 bits) of the body's hash.
fn checksum(body: &str) -> String {
    let mut h = StateHasher::new();
    h.write_bytes(body.as_bytes());
    let bits = h.finish();
    let hi = ALPHABET[usize::try_from((bits >> 5) & 31).unwrap_or(0)];
    let lo = ALPHABET[usize::try_from(bits & 31).unwrap_or(0)];
    String::from_utf8(vec![hi, lo]).unwrap_or_default()
}

fn config_bytes(config: &GenConfig) -> [u8; CONFIG_BYTES] {
    let mut out = [0u8; CONFIG_BYTES];
    out[..8].copy_from_slice(&config.seed.to_be_bytes());
    out[8..10].copy_from_slice(&config.systems.to_be_bytes());
    out[10] = config.regions;
    // out[11] is spare and stays 0.
    out
}

fn config_from_bytes(bytes: &[u8; CONFIG_BYTES]) -> GenConfig {
    let mut seed = [0u8; 8];
    seed.copy_from_slice(&bytes[..8]);
    GenConfig {
        seed: u64::from_be_bytes(seed),
        systems: u16::from_be_bytes([bytes[8], bytes[9]]),
        regions: bytes[10],
    }
}

/// 96 bits into 20 symbols; the last symbol carries 4 zero padding bits.
fn to_base32(bytes: &[u8; CONFIG_BYTES]) -> String {
    let value = bytes
        .iter()
        .fold(0u128, |acc, b| (acc << 8) | u128::from(*b))
        << 4;
    (0..CONFIG_SYMBOLS)
        .rev()
        .map(|i| char::from(ALPHABET[usize::try_from((value >> (i * 5)) & 31).unwrap_or(0)]))
        .collect()
}

fn from_base32(symbols: &str) -> Option<[u8; CONFIG_BYTES]> {
    if symbols.len() != CONFIG_SYMBOLS {
        return None;
    }
    let mut value = 0u128;
    for c in symbols.bytes() {
        let digit = ALPHABET.iter().position(|a| *a == c)?;
        value = (value << 5) | u128::try_from(digit).ok()?;
    }
    if value & 0xF != 0 {
        return None;
    }
    let value = value >> 4;
    let mut out = [0u8; CONFIG_BYTES];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::try_from((value >> ((CONFIG_BYTES - 1 - i) * 8)) & 0xFF).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests;
