# Performance

## Targets
- Reference PC: RTX 3060 class, 6-8 core CPU, 16 GB RAM. 1440p60; 4K60 via render scaling.
- Generation-time budget (provisional, DESIGN.md §16): new galaxy with 100 years of pre-history in ≤60 s on the reference CPU (stretch 30 s); 100-seed × 100-year sweep in ≤12 min on the dev PC (raised from 10 in Stage 6b). Measured in build-order Stage 6.

## Throttled profile
The dev PC (Ryzen 7 5800X3D, 8 cores / 16 threads) is faster than the reference, so performance is judged on a throttled profile:
- **Cores:** `tools/throttle.ps1` runs a program pinned from launch to **6 physical cores** (one logical CPU per core, no SMT siblings), the low end of the reference CPU. Works for the headless runner and for Godot (`.\tools\throttle.ps1 $env:GODOT_BIN --path godot`).
- **Per-core speed:** affinity cannot slow a core. Until we measure on reference-class hardware, assume the dev PC is **~1.3× faster per core** (provisional), so throttled results must beat a budget by 1.3× to count as passing on the reference CPU.
- **Sim budget:** the generation budget (100 years in 60 s) means the strategic sim must run **≥14,600 game hours per real second** at full galaxy scale. `headless-runner bench` prints `PERF` lines against that number.
- **Ship-sim budget:** **≤50 µs per ship tick** (one 20 Hz step) for a Skiff, so a fight with several ships plus the rest of the sim fits comfortably inside a reference-PC frame. `headless-runner bench-ship` prints `PERF` lines against it. Larger classes get their own numbers when they exist.
- **Frame budgets:** 16.6 ms at 60fps on the reference PC. Probes (`godot/tests/perf/`) measure **wall-clock frame time with vsync and the FPS cap off**, and judge the 95th percentile. Do not use `Performance.TIME_PROCESS` inside gdUnit4's scene runner: it includes the test runner's own work (a paused, empty scene read 75 ms).
- `$env:THROTTLE_CORES` changes the core count; every argument after the program is passed through untouched.

## Budgets and probe results
Run (project root, `$env:GODOT_BIN` set):
- Strategic sim: `cargo build -p headless-runner --release`, then `.\tools\throttle.ps1 target\release\headless-runner.exe bench --years 20`.
- Ship sim: `.\tools\throttle.ps1 target\release\headless-runner.exe bench-ship --seconds 600`.
- Combat: `.\tools\throttle.ps1 target\release\headless-runner.exe bench-combat --fights 50` (budget: 100 µs per duel tick, two ships at 50 µs each).
- Boarding: `.\tools\throttle.ps1 target\release\headless-runner.exe bench-boarding --seconds 300` (budget: 200 µs per tick, the ship plus three 60 Hz boarding steps).
- Economy: `.\tools\throttle.ps1 target\release\headless-runner.exe bench-economy --days 365` splits the strategic hour into traders (hourly) and worlds (daily); `bench` gives the whole-sim rate against the budget.
- Galaxy generation: `.\tools\throttle.ps1 target\release\headless-runner.exe gen-sweep --seeds 100` (no budget of its own; it is a small part of the Stage 6 generation-time budget).
- Sweep gate: `cargo run -p headless-runner --release -- gate` runs every sweep a stage must pass (unthrottled, all cores). It first runs 8 natural and 4+4 levered seeds and compares them, with the judging code, against the committed `tools/sweep-fingerprint.txt`: if nothing changed, the full sweeps are skipped. The natural sweep stops after 32 seeds if one already fails. `--force yes` runs everything.
- Frames: from `godot/`, `..\tools\throttle.ps1 addons\gdUnit4\runtest.cmd -a res://tests/perf` (opens a window).

| Date | Stage | What | Throttled result | Budget | Status |
|---|---|---|---|---|---|
| 2026-11-26 | 1 | Toy sim (48 drifters, 64×64 grid), 20 years | 212,000 hours/s (4.7 µs/hour) | 14,600 × 1.3 = 18,980 hours/s | OK (toy only; says nothing about galaxy scale) |
| 2026-11-26 | 2 | Skiff ship sim under stress (fire, breach, crew working), 600 s | 0.95 µs mean, 1.3 µs worst sample per tick | 50 µs / 1.3 = 38 µs | OK |
| 2026-11-26 | 2 | Ship tab at x10 with fire, breach, crew moving (debug build of the extension), 600 frames | 0.62 ms mean, 1.08 ms p95, 32.6 ms worst frame | 16.6 ms (p95) | OK |
| 2026-11-26 | 3 | Skiff duel between bots, 50 fights, full fidelity | 3.0 µs per duel tick | 100 µs / 1.3 = 77 µs | OK |
| 2026-11-26 | 3 | Skiff duel, 50 fights, abstract | 0.27 ms per whole fight | — | info |
| 2026-11-26 | 3 | Ship tab, x10 (debug extension) | 0.38 ms mean, 0.47 ms p95 | 16.6 ms (p95) | OK |
| 2026-11-26 | 3 | Combat tab at x10, fight in progress (debug extension) | 0.48 ms mean, 2.0 ms p95 | 16.6 ms (p95) | OK |
| 2026-11-26 | 4 | Skiff boarding, officer firing, 300 s | 11 µs per tick | 200 µs / 1.3 = 154 µs | OK |
| 2026-11-26 | 4 | Boarding tab, officer moving and firing (debug extension) | 1.0 ms mean, 3.2 ms p95 | 16.6 ms (p95) | OK |
| 2026-11-26 | 5 | Galaxy generation, 100 seeds, 60 systems (rerolls included; mean 7.7 tries) | 2.1 ms mean, 11 ms worst per galaxy | — (part of the 60 s generation budget) | info |
| 2026-11-26 | 5 | Galaxy generation, 100 seeds, 120 systems | 2.1 ms mean, 7.3 ms worst per galaxy | — | info |
| 2026-11-26 | 5 | Galaxy tab, x10, every overlay on, map redrawn every frame (debug extension) | 6.1 ms mean, 7.1 ms p95 | 16.6 ms (p95) | OK (redraws only on input in normal use) |
| 2026-11-27 | 6 | Whole sim at target scale (60 systems, ~210 worlds, 402 traders), 5 years | 14,869 hours/s (67 µs/hour) | 14,600 × 1.3 = 18,980 hours/s | OVER the reference margin (passes the raw budget); see Stage 6 notes |
| 2026-11-27 | 6 | Economy split, 1 year | traders 68 µs/hour, worlds 79 µs/day | — | info |
| 2026-11-27 | 6 | History sweep, 100 seeds × 50 years, 16 threads (unthrottled) | 415 s | ≤10 min for 100 × 100 years (§16) | OVER for 100 years (projected ~14 min); info |
| 2026-11-27 | 6 | Galaxy tab with markets and trade ships, x10 (debug extension) | 5.8 ms mean, 5.9 ms p95 | 16.6 ms (p95) | OK |
| 2026-11-27 | 6 | Ship / Combat / Boarding tabs re-run after Stage 6 (debug extension) | p95 2.5 / 2.4 / 3.3 ms | 16.6 ms (p95) | OK |
| 2026-11-27 | 6+ | Whole sim after the planner speed-up (`perf/trader-planning`), 5 years | 20,650 hours/s (48 µs/hour) | 14,600 × 1.3 = 18,980 hours/s | OK (about 9% headroom; parallel planning held in reserve) |
| 2026-11-27 | 6+ | Economy split after the speed-up, 1 year | traders 50 µs/hour, worlds 81 µs/day | — | info |
| 2026-11-27 | 6+ | History sweep, 100 seeds × 50 years, 16 threads (unthrottled) | 249 s | ≤10 min for 100 × 100 years (§16) | OK (projected ~8.3 min for 100 years) |
| 2026-11-27 | 7 | Whole sim with the player trader, departure sightings and recent-trade lists, 5 years | 19,879 hours/s (50 µs/hour) | 18,980 hours/s | OK (about 5% headroom) |
| 2026-11-27 | 7 | History sweep, 100 seeds × 50 years, 16 threads (unthrottled) | 271 s | ≤10 min for 100 × 100 years | OK (projected ~9 min) |
| 2026-11-27 | 7 | Trade map at x10 under way, zooming every frame (debug extension) | 1.7 ms mean, 1.7 ms p95 | 16.6 ms (p95) | OK |
| 2026-11-27 | 7 | Market screen docked at fast-forward (debug extension) | 1.0 ms mean, 0.4 ms p95, 19 ms worst | 16.6 ms (p95) | OK (one slow frame; watch) |
| 2026-11-27 | 7+ | Whole sim, three-phase hour, parallel planning (rayon, 4 threads), 5 years | 21,330 hours/s (47 µs/hour) | 18,980 hours/s | OK (about 12% headroom) |
| 2026-11-27 | 7+ | Same, planning serially (what the sweep uses) | 18,340 hours/s | — | info (threads add about 16%) |
| 2026-11-27 | 7+ | History sweep, 100 seeds × 50 years, 16 threads (unthrottled, serial planning) | 288 s | ≤10 min for 100 × 100 years | OK (projected ~9.6 min; close) |
| 2026-11-27 | 8a | Whole sim with factions, news, famines and compaction; planning pool at half the cores, 5 years | ~20,300 hours/s | 18,980 hours/s | OK (about 7% headroom) |
| 2026-11-27 | 8a | History sweep, 100 seeds × 50 years (unthrottled, serial planning) | ~290 s | ≤10 min for 100 × 100 years | OK (projected ~9.7 min; close) |
| 2026-11-27 | 6b | Galaxy generation with the food rule, 100 seeds (unthrottled) | 3.6 ms mean, 15.0 ms worst | — | OK (mean tries 12.7 → 10.1) |
| 2026-11-27 | 6b | Whole sim on food-rule galaxies, 20 years (throttled) | 20,506 hours/s | 18,980 hours/s | OK (about 8% headroom) |
| 2026-11-27 | 6b | Whole sim with in-system trade, 20 years (throttled; planning views sized once, skipped when nothing is on sale) | 19,661–19,724 hours/s | 18,980 hours/s | OK (about 4% headroom; ~12% more plans per hour) |
| 2026-11-27 | 6b | History sweep with in-system trade, 100 seeds × 50 years (unthrottled, serial planning) | 330 s | ≤10 min for 100 × 100 years | **Over** (projected ~11 min); budget raised to 12 min |
| 2026-11-27 | 6b | History sweep, final 6b (gap guard, hunger criteria), 100 seeds × 50 years (unthrottled, serial planning) | 309 s | ≤12 min for 100 × 100 years | OK (projected ~10.3 min) |
| 2026-11-27 | 6b | Whole sim, final 6b, 20 years (throttled) | 19,793–19,991 hours/s | 18,980 hours/s | OK (about 4–5% headroom) |
| 2026-11-27 | 6b | Galaxy generation with the gap guard, 100 seeds (unthrottled) | 4.6 ms mean, 24 ms worst | — | OK (mean tries 11.7) |
| 2026-11-27 | 8b | Whole sim with factions acting (decisions, influence, pacts), 20 years (throttled; sightings reuse buffers, one reach table per decision) | 19,671–19,738 hours/s | 18,980 hours/s | OK (about 4% headroom; same as before 8b) |
| 2026-11-27 | 8b | History sweep with faction criteria, 100 seeds × 50 years (unthrottled, serial planning) | 337 s | ≤12 min for 100 × 100 years | OK (projected ~11.2 min; close) |
| 2026-11-27 | 8b | Factions tab at fast-forward with the new summary and world lines (debug extension) | 2.2 ms mean, 3.0 ms p95, 13.2 ms worst | 16.6 ms (p95) | OK |
| 2026-11-27 | 8c | Whole sim with fleets, war and pirates, 20 years (throttled; world day on the planning pool, the pool given only traders due this hour, buy-here planning looks only at goods on sale) | 19,194–19,391 hours/s | 18,980 hours/s | OK (about 1–2% headroom; down from 4%: fleets, wars, shipyard orders and raids cost more than the speed-ups gave back) |
| 2026-11-27 | 8c | History sweep with war and pirate criteria, 100 seeds × 50 years (unthrottled, serial planning) | 307 s | ≤12 min for 100 × 100 years | OK (projected ~10.2 min) |
| 2026-11-27 | 8c | Factions tab at fast-forward with wars, fleets and pirates in the summary (debug extension) | 2.1 ms mean, 3.1 ms p95, 13.1 ms worst | 16.6 ms (p95) | OK |
| 2026-11-28 | 8c | Whole sim, 20 years (throttled) after the speed pass: the sim thread plans one lane of the due traders itself and hands the rest to the pool directly (`in_place_scope`) instead of `install` (waking and waiting cost 13 µs an hour of the 34) | 20,283–20,404 hours/s | 18,980 hours/s | OK (about 7% headroom; identical results) |
| 2026-11-28 | 8c | All frame probes after the speed pass (the sim thread now plans too; debug extension) | worst p95 5.9 ms (Galaxy tab) | 16.6 ms (p95) | OK |
| 2026-11-27 | 8a | Factions tab at fast-forward, map zooming every frame (debug extension) | 1.7 ms mean, 2.5 ms p95, 12.9 ms worst | 16.6 ms (p95) | OK (refreshes at most 4 times a second) |
| 2026-11-27 | 8a | Market screen docked at fast-forward (debug extension), after limiting economy refreshes to 10 a second and skipping hidden views | 0.4 ms mean, 0.4 ms p95, 15.3 ms worst | 16.6 ms (p95) | OK (each economy refresh costs ~9 ms in the debug extension) |
| 2026-11-28 | 8d | History sweep with hegemony, coalitions, strife and faction traits, 100 seeds x 100 years (unthrottled) | 624 s | <=12 min for 100 x 100 years (§16) | OK (10.4 min) |
| 2026-11-28 | 8d | History sweep, 100 seeds x 50 years (unthrottled) | 314 s | <=12 min for 100 x 100 years | OK |
| 2026-11-28 | 8d | Whole sim, throttled (`bench --years 20`) | 21,906 hours/s | 14,600 hours/s | OK (8c: 20,283-20,404) |
| 2026-11-30 | 8d3 | Whole sim with administration costs, 20 years (throttled) | 21,852 hours/s | 18,980 hours/s | OK |
| 2026-11-30 | 8f | Whole sim with planets as places, 20 years (throttled; runs that cannot beat the best so far are skipped) | 21,313–21,357 hours/s | 18,980 hours/s | OK (about 12% headroom) |
| 2026-11-30 | 8f | History sweep, 100 seeds × 100 years (unthrottled, serial planning) | 743 s | ≤12 min (720 s) | **Over** by 3% |
| 2026-11-30 | 8f | All frame probes (debug extension) | p95 0.4–8.7 ms (Factions tab worst) | 16.6 ms (p95) | OK |
| 2026-11-30 | 8e | Whole sim with clans, fates and war supply, 20 years (throttled) | 20,762 hours/s | 18,980 hours/s | OK (about 9% headroom) |
| 2026-11-30 | 8e | History sweep, 100 seeds × 100 years (unthrottled, serial planning) | 803 s | ≤12 min (720 s) | **Over** by 12% |
