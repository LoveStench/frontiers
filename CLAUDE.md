# CLAUDE.md

## Project
Frontiers (internal name): a captain's-chair spaceship contracts and trading game set in a fully simulated, autonomous galaxy. Factions fight, trade and scheme without the player; the player is one outfit among many, taking contracts, building reputation and tipping the balance over time. Ship-to-ship combat and boarding are played; the galaxy is simulated.

Design doc: `docs/DESIGN.md` is the one source of truth for the design. Before starting a feature, read the sections it touches, plus §1 (pillars) and §16 (technology and hard-to-change decisions). If a request conflicts with it, ask before building. When a design decision changes, update that file (and its changelog) in the same task. Tags: [DECIDED], [PROPOSED], [OPEN]. Do not build on an [OPEN] item without asking.

Companion docs: `docs/build-order.md` (stages and their exit criteria), `docs/art-bible.md`, `docs/audio-bible.md` (briefs for human artists and audio specialists), `docs/performance.md`, `docs/changelog.md` (milestone history), `docs/ship-layout-format.md` (Tiled ship layout schema), `UI_DESIGN.md` (UI principles for the player-facing game; its PROPOSED and OPEN items are not decided).

## Tech
- **Simulation:** Rust, in a cargo workspace. Headless and deterministic. This is the game; the front end only shows it.
- **Front end:** Godot 4.7, 2D, GDScript for thin UI code. Godot 4 syntax only; no Godot 3 APIs. Static typing on all GDScript variables, parameters and return types.
- **Bridge:** godot-rust (GDExtension). Confirm it supports Godot 4.7 in the first spike before relying on it.
- **Platforms:** Windows x86-64 and Linux x86-64. Keyboard and mouse only (no Steam Deck or controller target).
- **Targets:** reference PC = RTX 3060 class, 6-8 core CPU, 16 GB RAM (1440p60, 4K60 via render scaling). The dev PC is faster than the reference, so performance is judged on the throttled profile (see `docs/performance.md`).

## Project structure
- `crates/sim-core/`: the simulation's ground truth (galaxy, factions, economy, crews, ship, boarding). No Godot dependency.
- `crates/sim-beliefs/`: what a decision-maker can know: observation and belief types, the public rules, known geography, seeded RNG streams.
- `crates/sim-ai/`: faction and crew decisions as pure functions over beliefs. Depends on `sim-beliefs` and `sim-data`, never `sim-core` (DESIGN.md §16 item 3).
- `crates/sim-data/`: loading and validating content definitions.
- `crates/godot-bridge/`: the only crate that knows about Godot. Exposes commands in, snapshots and events out.
- `crates/headless-runner/`: batch runs and seed sweeps; writes results to `out/` (gitignored).
- `data/`: content the user authors: TOML definitions, CSV tables, Tiled ship layouts. A lint command validates all of it with clear errors. Content is baked into the build by `crates/sim-data/build.rs` (not read from disk at runtime), so rebuild after changing it.
- `godot/`: the Godot project (`scenes/`, `scripts/`, `assets/`, `resources/`, `autoloads/`), grouped by feature as in Conventions. `godot/bin/` holds the built extension (gitignored; filled by `tools/build-bridge.*`).
- `tools/`: development tools (bridge build scripts, export smoke test, placeholder art and sound generators, analysis scripts).
- `godot/tests/`: Godot-side tests (`unit/`, `e2e/`, `perf/`, `helpers/`), inside the Godot project so gdUnit4 can load them as `res://tests/...`. Rust tests live in each crate.
- `docs/`: see above. `assets/` and `conceptArt/` are not renamed or moved without asking.

## Architecture rules (these protect hard-to-change decisions; see DESIGN.md §16)
- **Sim/UI boundary:** the UI sends **commands** and receives **snapshots and events**. No game rules in GDScript. No UI code in sim crates.
- **Determinism (hard rule):** the same seed and version give the same galaxy on Windows and Linux. So: fixed timestep; seeded RNG streams (never global randomness); no system time in the sim; use the pure-Rust `libm` crate for sin/cos/exp/pow/ln; no fast-math; no `HashMap`/`HashSet` iteration order in sim code (use ordered or index-based maps); deterministic thread partitioning and ordered reductions; no floats that feed the sim through platform-dependent paths.
- **Beliefs only:** faction and crew AI read from the belief store, never ground truth. The API makes ground truth unreachable from AI code.
- **Same rules for everyone:** the player is a crew with an input source. Never special-case the player in sim logic.
- **No observer effect:** abstract and full-fidelity resolution share one state schema and give statistically equivalent results. Materialising a fleet conserves state; nothing is re-rolled.
- **Seeds:** a seed is one shareable string that encodes game version, content-data hash and generation config. It works across Windows and Linux on the same version; entering one from another version or content hash fails clearly.
- **Data-driven:** goods, factions, ship classes, contracts and numbers live in `data/`, not in code. Balance numbers are easy-to-change data.
- Anything on the "hardest to change" list in DESIGN.md §16: stop and bring the user the options before building.

## Conventions
- Rust: `rustfmt` default, `clippy` clean (warnings are errors). No `unsafe` without asking. Small modules; functions over ~40 lines get split. Prefer plain structs and pure functions so rules are testable without a scene or the bridge.
- GDScript: one root script per scene, named after the scene (`ship_deck.tscn` -> `ship_deck.gd`). Composition over monoliths. Signals between scenes, not hardcoded paths. `@export` for tunables. `snake_case` for files, variables and functions; `PascalCase` for classes and nodes.
- Keep every function short and every module single-purpose.

## Scenes and the editor
- For UI that follows an approved whiteboard design, I author the scenes, themes and scripts; the user reviews and adjusts them in the editor.
- Make `.tscn` edits as small as possible and say which node or connection they affect.
- Do not hand-edit `.import` files or anything under `.godot/`.
- UI is designed first as a whiteboard or artifact and approved by the user before it is implemented.
- Before any UI work, read `UI_DESIGN.md`. Design each screen or UI feature with `/ui-screen <screen>` and stop at each of its approval points. Do not build on its PROPOSED or OPEN items without asking.

## Art and audio
- Placeholders only: procedural art and synthesised audio, generated by scripts in `tools/`. Never claim placeholder assets are final.
- Keep `docs/art-bible.md` and `docs/audio-bible.md` current as features add things the player sees or hears, so a human artist or audio specialist can work from them. All shipped assets are human-made.
- Audio pass (placeholder recipes in `tools/gen_sounds.ps1`, regenerate with `.\tools\gen_sounds.ps1`; cues in `docs/audio-bible.md`): when a feature adds something the player sees or does, in the same task add a cue (sim events map to cues in the UI layer), add a placeholder recipe in `tools/`, regenerate, add a test that the cue fires, and list the new cues in the summary. Dev-only debug views (god views, sim debug screens) are exempt.

## Validation
After any change, run the checks that apply:
- Rust: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- Godot import (if `godot/` changed): `& $env:GODOT_BIN --headless --path godot --import`. Check output for `ERROR` or `SCRIPT ERROR` lines, not just the exit code.
- Data (if `data/` changed): `cargo run -p headless-runner -- lint`. A change to ship content or tuning also changes the golden ship hash; update it deliberately and say why in the commit.
- Determinism and parity: the golden-hash tests (`crates/sim-core/tests/golden_*.rs`, part of `cargo test`) must pass on every build. The parity tests (`crates/sim-core/tests/combat_parity.rs`) are ignored in debug builds; run `cargo test -p sim-core --release --test combat_parity` whenever ship, combat or LOD code or content changes.
- Performance: run the probes if a change touches drawing, scenes or the per-tick sim cost.
- UI screenshots (every test run where `godot/`, the bridge or anything the UI shows changed): run the screenshot suite and **look at every image** in `out/screenshots/` (start and after years of fast-forward, trade screens and each dev tab) for clipping, overflow, overlap, unreadable or contradictory text and anything else broken, before reporting the task done. Each shot also fails if the trade screen needs more than 1280x720.
- **Sweeps:** tune with a quick sweep (`sweep --seeds 32 --years 50`, about 2 minutes). Run the full gate once per stage, on the final numbers: `sweep --seeds 100 --years 100` (also judged as it stood at 50 years) and the levered sweeps at 60 years (`--lever hegemon=cromdar`, `--lever hegemon=merchants`). A longer levered run is needed only when hegemony or strife rules change. `gate` runs all three in one command, skips them when the committed fingerprint shows nothing changed, and writes a new fingerprint to commit with the change.
A task is not done until all of these pass.

## Testing
- **Rust unit tests** for every new or changed function with logic, in the same task. Bug fixes start with a failing test that reproduces the bug. One behaviour per test; cover normal, edge (zero, negative, max) and error cases. Name tests `<thing>_<behaviour>_<expected>`.
- **Determinism tests:** a golden-hash test runs a fixed seed for N sim years and compares a state hash; CI (run for each RC) compares the hash across Windows and Linux. A hash change must be deliberate and explained.
- **Parity tests:** the same engagement in abstract and full-fidelity modes must give statistically equivalent outcome distributions. The same seed with and without a player bubble must match on territory, wealth and faction fates across many seeds.
- **Headless success criteria:** the seed sweep checks DESIGN.md §4 (stability, variety, hegemony cycle, churn, parity, player-bot lever test). Results go to `out/` and are analysed with DuckDB/Python so we can look at them together.
- **Godot tests:** gdUnit4 (`godot/addons/gdUnit4/`, v6.2.3, do not edit it). Unit tests mirror `scripts/`; e2e tests cover each player-facing flow using `TestInput`, input-map actions (not raw keys), signal/condition waits and `simulate_frames`; perf probes carry frame budgets. Keep Godot tests to UI behaviour; rules are tested in Rust.
- Never delete, skip or weaken an existing test to make it pass. If a test looks wrong, say why and ask.
- When reporting a task as done, say which tests you added and confirm they pass.

## Running things (PowerShell, project root)
The user works on two PCs with different user folders; Godot is in the home folder on both.
- Set Godot once per session: `$env:GODOT_BIN = "$HOME\Godot_v4.7.2-stable_win64.exe\Godot_v4.7.2-stable_win64_console.exe"` (update the version here when upgrading).
- Rust: `cargo build --workspace`, `cargo test --workspace`. The toolchain is pinned in `rust-toolchain.toml`.
- Build the extension into the Godot project before opening or testing it: `.\tools\build-bridge.ps1` (add `-Release` before exporting; Linux: `tools/build-bridge.sh [--release]`).
- Export and smoke-test (Windows; needs the 4.7.2 export templates installed): `& $env:GODOT_BIN --headless --path godot --export-release Windows ../build/windows/Frontiers.exe`, then `bash tools/smoke-export.sh build/windows/Frontiers.exe`. Builds go to `build/` (gitignored).
- Headless runner (flags are defined in `crates/headless-runner/src/args.rs`; keep these lines current):
  - One run: `cargo run -p headless-runner --release -- run [--seed <string> | --seed-number <n>] [--years <n>]` prints the seed string, event count and state hash.
  - Chronicle: `cargo run -p headless-runner --release -- chronicle [--seed <string> | --seed-number <n>] [--years <n>] [--lever hegemon=<faction> | fall=<faction>]` prints the headline history, per-decade counts, what each faction believes, each faction's worlds, treasury (with daily levy and upkeep), leader and pacts, contracts, crews' records and opinions of ships met, and the save size.
  - Benchmark: `cargo run -p headless-runner --release -- bench --years 20` prints `PERF` lines; judge it under the throttled profile: `.\tools\throttle.ps1 target\release\headless-runner.exe bench --years 20` (see `docs/performance.md`).
  - Ship benchmark: `.\tools\throttle.ps1 target\release\headless-runner.exe bench-ship --seconds 600`.
  - Combat benchmark: `.\tools\throttle.ps1 target\release\headless-runner.exe bench-combat --fights 50`.
  - Boarding benchmark: `.\tools\throttle.ps1 target\release\headless-runner.exe bench-boarding --seconds 300`.
  - Content lint: `cargo run -p headless-runner -- lint [--data <dir>]`.
  - One galaxy: `cargo run -p headless-runner --release -- gen [--seed <string> | --seed-number <n>] [--systems <n>] [--regions <n>]` prints its regions, chokepoints, longest lanes and §14b rule checks.
  - Generation sweep: `cargo run -p headless-runner --release -- gen-sweep [--seeds 100] [--systems <n>] [--regions <n>]` writes `out/gen_sweep.csv`, prints first-try failure counts (for tuning `data/galaxy/generation.toml`) and fails if any seed breaks a rule.
  - History sweep: `cargo run -p headless-runner --release -- sweep [--seeds 100] [--years 50] [--lever hegemon=<faction> | fall=<faction>]` runs seeds on every core, judges runs over 50 years at 50 years too, checks the §4 criteria (economy, factions, war, pirates, hegemony, churn; a levered run is judged on hegemony and churn only) and writes `out/sweep_years.csv` and `out/sweep_seeds.csv`; then `python tools/analyse_sweep.py` writes `out/sweep_report.html` (dev-only; needs `pip install duckdb`).
  - Sweep gate: `cargo run -p headless-runner --release -- gate [--force yes]` runs the stage's sweeps (natural 100 seeds × 100 years, then levered cromdar and merchants at 60 years), skipping them if `tools/sweep-fingerprint.txt` (committed) matches a short run of the first seeds; the natural sweep stops after 32 seeds if one already fails. Commit the fingerprint it writes.
  - Hunger diagnosis: `cargo run -p headless-runner --release -- hunger [--seeds 100] [--years 50]` writes `out/hunger_worlds.csv` (per world: days hungry, staples short, deliveries against need, traders with a fresh sighting, hours to the nearest makers) and prints a summary.
  - Economy benchmark: `.\tools\throttle.ps1 target\release\headless-runner.exe bench-economy --days 365` times the hourly trader step and the daily world step.
- UI screenshots (window opens), from `godot/` with `$env:GODOT_BIN` set: `.\addons\gdUnit4\runtest.cmd -a res://tests/screenshots`, then open the PNGs in `out/screenshots/`.
- Godot perf probes (window opens; leave the PC alone), from `godot/` with `$env:GODOT_BIN` set: `..\tools\throttle.ps1 addons\gdUnit4\runtest.cmd -a res://tests/perf`, then read the `PERF` lines.
- Godot unit tests (headless, from `godot/`): `.\addons\gdUnit4\runtest.cmd -a res://tests/unit --ignoreHeadlessMode --headless`; e2e and perf open a window (leave the PC alone during perf probes and read the `PERF` lines). The runner prints `Remote Debugger: Unable to connect...` errors at startup; these are expected, so judge the run by the summary.
- When a gdUnit4 test fails, it skips the rest of that file; rerun after fixing and check per-file counts.

## Formatting and linting
A pre-commit hook (`.githooks/pre-commit`) runs `rustfmt` and `clippy` on staged Rust, and GDScript Formatter on staged `.gd` files (`addons/` excluded), then re-stages. Set up once per clone: `git config core.hooksPath .githooks`, and put the formatter binary at `.tools/` (gitignored): GDQuest GDScript Formatter 0.28.0 (github.com/GDQuest/GDScript-formatter releases), saved as `.tools/gdscript-formatter.exe`. Never turn the checks off or bypass the hook. A file with unstaged changes blocks the commit; stage or stash first.

## Branches and commits
- I break the work into **stages** and name them (for example `stage/01-sim-skeleton`). Each stage is a branch cut from `main`.
- I commit in small, reviewable commits on the stage branch. I do not push or merge to `main` unless asked. **The user signs off on everything that goes into `main`; the end of each stage is a playtest point**, so I hand over a playable or inspectable build and the stage's test results first. When the user says a stage is done, it is merged to `main` with a merge commit (no squash, no rebase), the branch is **kept** (not deleted), and `main` is tagged. This lets the user diff any stage branch against `main` when something regresses.
- Before merging, `main` is checked against the golden-hash and parity tests.
- **Pushing:** I push the stage branch at checkpoints (a finished feature, or when asking for review), not after every commit; commits stay small and go up in batches.
- **CI** runs only by hand, when the user wants a release candidate (RC) (`gh workflow run CI --ref <branch>`); it never runs on push or merge, to stay inside the account's Actions limits. Stage merges and tags rely on the local checks in Validation. For an RC I run it, fix anything that fails and re-run until both platforms are green; its builds are kept for 2 days, so download them promptly. Cross-platform hash agreement is only checked by CI, so a determinism break between Windows and Linux can surface late, at the next RC.
- One stage touches one concern; keep stages small enough to review and compare.

## Releases
The whole build order is one version: the workspace stays `0.0.0` until Stages 0-17 are done, then `v0.1.0` is released. The release workflow is written in Stage 17; until then CI (`.github/workflows/ci.yml`), run by hand for each RC, builds and uploads test builds. Once it exists, pushing a `v*` tag runs the release workflow: it builds the Rust workspace for Windows and Linux, runs the Rust tests and the golden-hash test on both, imports the Godot project, exports the Windows and Linux presets, and attaches the builds to a GitHub Release. If any test fails, nothing is published. `tools/`, `docs/`, `data/` and `out/` sit outside `godot/`, so they never ship; the export presets exclude `tests/*`, `addons/gdUnit4/*` and `reports/*` (gdUnit4 output) inside `godot/`; keep that list current when adding dev-only folders. When upgrading Godot, update the version in the workflow too. Steam features (achievements, cloud saves) have hooks but are switched on later.

## Workflow
- For changes that affect the design, touch more than one crate, or touch a "hardest to change" item, propose a plan first and wait for approval. Small, contained changes: just do them.
- One feature per task. Keep changes small and reviewable.
- Do not add dependencies, crates, plugins or addons without asking.
- When something is unclear, ask one focused question instead of guessing.
- Build for good performance by default. If a change would significantly affect performance, or the fastest version would make the work much slower or harder, stop and bring the options and trade-offs before building.
- Push back when a design or technical choice looks weak; explain why and offer alternatives.
- After finishing, summarise what changed, which files were touched, and the tests added.

## Status
Design complete (DESIGN.md Draft 76; planets and map levels are §5f). Build order approved (`docs/build-order.md`). Stages 0-7, 6b and all of 8 merged (tags `stage-00` to `stage-07`, `stage-06b`, `stage-08a` to `stage-08d`, `stage-08d2`, `stage-08d3`, `stage-08f`, `stage-08e`). Parallel trader planning merged (tag `perf-parallel-planning`). Stage 9 parts 1-3 merged (tags `stage-09-parts1-2`, `stage-09-part3`); part 4 (crew records and opinions) built on the stage branch, awaiting sign-off. Next: part 5 (player bot), when the owner says so. Keep this section to a few lines; milestone history goes in `docs/changelog.md`.
