//! `lint`: validates every content file in a directory and lists all errors.

use std::path::Path;

use sim_data::Content;

/// Loads the content in `dir`; prints a summary or every error.
pub fn lint(dir: &str) -> Result<(), String> {
    match Content::from_dir(Path::new(dir)) {
        Ok(content) => {
            println!(
                "lint: OK ({} ships, {} system kinds, {} scenarios, {} world types)",
                content.ships.len(),
                content.systems.len(),
                content.scenarios.len(),
                content.galaxy.world_types.len()
            );
            Ok(())
        }
        Err(errors) => {
            for e in &errors {
                println!("{e}");
            }
            Err(format!("lint: {} error(s) in {dir}/", errors.len()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lint_real_data_passes() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data");
        assert_eq!(lint(dir), Ok(()));
    }

    #[test]
    fn lint_empty_dir_reports_missing_files() {
        let dir = std::env::temp_dir().join("frontiers-lint-empty");
        let _ = std::fs::create_dir_all(&dir);
        let result = lint(&dir.display().to_string());
        assert!(result.is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
