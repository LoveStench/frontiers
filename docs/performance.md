# Performance

## Targets
- Reference PC: RTX 3060 class, 6-8 core CPU, 16 GB RAM. 1440p60; 4K60 via render scaling.
- Steam Deck: 800p at 30fps on low tiers.
- Generation-time budget (provisional, DESIGN.md §16): new galaxy with 100 years of pre-history in ≤60 s on the reference CPU (stretch 30 s); 100-seed × 100-year sweep in ≤10 min on the dev PC. Measured in build-order Stage 6.

## Throttled profile
The dev PC (Ryzen 7 5800X3D, 8 cores / 16 threads) is faster than the reference, so performance is judged on a throttled profile:
- **Cores:** `tools/throttle.ps1` runs a program pinned from launch to **6 physical cores** (one logical CPU per core, no SMT siblings), the low end of the reference CPU. Works for the headless runner and for Godot (`.\tools\throttle.ps1 $env:GODOT_BIN --path godot`).
- **Per-core speed:** affinity cannot slow a core. Until we measure on reference-class hardware, assume the dev PC is **~1.3× faster per core** (provisional), so throttled results must beat a budget by 1.3× to count as passing on the reference CPU.
- **Sim budget:** the generation budget (100 years in 60 s) means the strategic sim must run **≥14,600 game hours per real second** at full galaxy scale. `headless-runner bench` prints `PERF` lines against that number.
- **Frame budgets** (Godot perf probes, from Stage 2 when there is something to draw): 16.6 ms at 60fps on the reference PC; 33.3 ms at 30fps on the Steam Deck.

## Budgets and probe results
Run: `cargo build -p headless-runner --release`, then `.\tools\throttle.ps1 target\release\headless-runner.exe bench --years 20`.

| Date | Stage | What | Throttled result | Budget | Status |
|---|---|---|---|---|---|
| 2026-11-26 | 1 | Toy sim (48 drifters, 64×64 grid), 20 years | 212,000 hours/s (4.7 µs/hour) | 14,600 × 1.3 = 18,980 hours/s | OK (toy only; says nothing about galaxy scale) |
