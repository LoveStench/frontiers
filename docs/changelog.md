# Changelog (milestone history)

Stage merges to `main`, newest first. Design-doc drafts are logged in DESIGN.md §17.

- **Stage 0: scaffold, tooling and bridge spike** (`stage/00-scaffolding`, tag `stage-00`). Cargo workspace (`sim-core`, `sim-data`, `godot-bridge`, `headless-runner`), Rust 1.100.0 pinned; Godot 4.7.2 project with godot-rust 0.5.6 (`api-4-7`) showing a value from the sim; gdUnit4 v6.2.3; Windows and Linux export presets with an export smoke test; pre-commit hook; CI on Windows and Linux (runs after merges to `main`). Decided along the way: Forward+ renderer, one version (`0.1.0`) for the whole build order.
