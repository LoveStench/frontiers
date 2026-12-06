# Build order [DECIDED]

Each stage is a branch (`stage/NN-name`) cut from `main`. It ends with a playable or inspectable build plus test results, and merges only on the user's sign-off (merge commit, branch kept, `main` tagged). Scope can move between stages with approval.

**Versioning:** the whole build order (Stages 0-17) is one version: the workspace stays at `0.0.0` until it is all done, then `v0.1.0` is tagged and released. Stage merges tag `main` with stage tags, not version tags.

**Principle:** prove the tech stack end to end first, then retire the riskiest unknowns with small playable toys (ship sim, ship combat with parity, boarding), then build the galaxy sim first with test levers, with one thin player slice early to check the galaxy UI. The full player experience comes last.

Phases at a glance:
- **A. Stack (0-1):** Rust, Godot and the bridge work together, deterministically, on Windows and Linux.
- **B. Risk toys (2-4):** ship sim, ship combat with LOD parity, boarding. Each is playable in a debug view.
- **C. Galaxy sim (5-12):** generation, economy, a thin trader slice, factions, reputation and contracts, remaining factions, history.
- **D. Player game (13-17):** ship incidents and crew autonomy (13a), full UI (13b), combat and boarding in the galaxy, progression, platform polish.

## A. Stack

### Stage 0: Scaffold, tooling and bridge spike
- Cargo workspace (`sim-core`, `sim-data`, `godot-bridge`, `headless-runner`), Godot 4.7 project, `data/`, `tools/`, `tests/`, companion docs.
- Pre-commit hook (rustfmt, clippy, GDScript Formatter); GitHub Actions CI on Windows and Linux; `.gitignore` for `target/`, `out/`, `.tools/`.
- **Spike: godot-rust on Godot 4.7.** The extension loads and a scene shows a value from Rust; the Windows and Linux export presets build.
- Exit: CI green on both platforms; Godot shows a number from Rust; exported builds run.

### Stage 1: Determinism core and boundary
- Integer tick clock (hourly strategic, daily economy, 20 Hz ship sub-step), seeded RNG streams, `libm`, ordered containers, state hash, append-only event log.
- Sim on its own thread; command queue in, immutable snapshots and events out; pause and speed controls.
- Save/load with format version and content hash; seed string encode and validate.
- Golden-hash test compared across Windows and Linux in CI.
- Throttled performance profile defined (CPU affinity limit, frame budgets, `PERF` probe lines) and the first per-tick cost measured against it (`docs/performance.md`).
- Exit: a toy sim ticks in Godot with pause and speeds; identical hash on both platforms; a seed or save from another version is refused clearly.

## B. Risk toys

### Stage 2: Ship sim (risk 1)
- One Skiff hull from Tiled JSON: rooms and zones, doors, power grid (breakers, shedding, batteries, conduits), life support (O₂, CO₂, pressure, temperature), heat and radiators, fire, breaches, damage, crew posts.
- Debug deck-plan view (placeholder art): click to breach, start fires, cut conduits; give crew orders.
- Exit: deterministic scenario tests (a breach vents a room, fire spreads and is put out, shedding keeps life support up); per-tick cost within budget on the throttled profile; **you can poke the ship and watch it react**.

### Stage 3: Ship combat and LOD parity (risk 2)
- Full-fidelity ship-to-ship combat on the ship sim: volleys, energy split (guns, thrusters, shields), arcs, hits on compartments, heat into fires.
- Abstract attrition combat on the **same state schema**; materialise mid-fight and write back with nothing re-rolled. This fixes the shared schema before fleets are built on it.
- Parity tests: the same engagement in both modes gives statistically equivalent outcomes.
- Debug view: two ships exchanging volleys, controlled by orders.
- Exit: parity tests pass; **you can fight one ship against another and judge the feel**.

### Stage 4: Boarding feel (risk 3)
- Top-down boarding on the ship sim: the officer (shield, ammo, kit), standard crew, an elite and a specialist; three or four environment interactions (vent, cut power to a door, fire, conduit); a time-stopped bubble stub; surrender on captain death.
- Placeholder art and sound; art bible and audio bible started.
- Exit: **you play it and decide whether the feel is right.** If not, we change §9 before building on it.

## C. Galaxy sim

### Stage 5: Galaxy generation and data pipeline
- Regions, lane graph, chokepoints, world types, water-world floor; TOML/CSV loading and the lint command.
- Debug galaxy map in Godot (dev god view).
- Exit: 100 seeds generate valid galaxies that meet the §14b rules; the lint gives clear errors on broken data.

### Stage 6: Economy at scale
- Goods, industries, consumption, prices, currencies, shortages; physical NPC trade ships (~400) along lanes.
- Headless runner and seed sweep; first analysis dashboard (DuckDB/Python).
- **Scale benchmark:** measure per-tick cost at target size and set the generation-time budget (§16).
- Exit: 50 sim years across seeds with no NaNs, the global-trade floor held, shortages emerging on their own; benchmark results against the budget.

### Stage 6b: Trade logistics (added during 8a)
- Found in 8a: about 40 of ~210 worlds starve again and again on most seeds because the trader planner never connects distant gluts with starving regions (its memory fills with local markets, fetch runs are only a fallback, and it never trades between worlds in the same system).
- Redesign how traders find and choose runs (in-system trade, knowledge of producers, comparing every kind of run) within the speed budget.
- Exit: the sweep's chronic-hunger criterion passes (share of world-days hungry and the worst world's share under agreed limits), with every other §4 criterion and the speed budget still met.
- As built: `headless-runner hunger` diagnosed it as distance and supply, not knowledge. Generation now keeps every world within 48 h of a farm, never makes food or medicine a region's gap, and never lets a gap take a region's own food or water; traders also trade between worlds in one system. Limits (per seed ≤2% of world-days hungry and no world above 25%; median seed ≤0.5% and its worst world ≤10%) are sweep criteria, and 100/100 seeds pass.

### Stage 7: Trader slice (first galaxy playable)
- The player as a crew with an input source (no special cases): buy, sell, travel along lanes in real time with pause and speeds.
- Minimal galaxy map and market screen, whiteboarded and approved first; belief versus live prices shown differently.
- Exit: **you can trade your way around a living economy** and see prices move from other ships' trade.

### Stage 8: Factions v1 and beliefs (split into 8a-8e, each a stage and a playtest point)
Federation, Merchants, Cromdar and Pirates first. The overall exit is unchanged: hegemony and coalition cycles appear in the sweep; AI code cannot reach ground truth; a readable chronicle.

#### Stage 8a: Beliefs and news
- `sim-beliefs` and `sim-ai` crates (DESIGN.md §16 item 3); the NPC trader planner moves into `sim-ai`.
- Factions as belief holders with hubs; news carried by ships to a faction's hub, then known faction-wide (§5c); the chronicle and event-log compaction (§16 item 6).
- Dev-only faction tab: beliefs against truth, the chronicle.
- Exit: AI cannot reach ground truth (compile-time, plus a test); news arrives late and can be missed; a chronicle you can read.

#### Stage 8b: Factions core
- Influence on worlds, treasuries, the shared action set scored by drive, temperament, leader and desperation; leaders and succession; affinity and pacts. Peaceful expansion over independents.
- Exit: factions grow, compete and make pacts on beliefs; the sweep stays stable.
- As built (DESIGN.md §7b "As built: factions core", Draft 55): influence 0-1000 with control at 600 and keep at 500; welfare-scaled levies against upkeep that grows with distance from the hub, and unrest that sheds a realm's costliest world; weekly decisions in `sim-ai` (expand, consolidate, propose or break a pact); leaders with strength, lifespans and succession; two-sided pacts that share beliefs; faction sweep criteria (every faction survives, none above 60%, at least 5% independent, pacts happen). 100/100 seeds pass. The dev Factions tab shows holdings, treasury, leader, pacts and control. Not in 8b: Pirates (8c), Cromdar's succession by challenge (needs wars), anything that spends the treasuries (8c fleets).

#### Stage 8c: Fleets and war
- Fleets built from goods bought on the market; movement, supply lines and blockades; battles as pairings of Stage 3 duels; territory changing hands; pirate havens and prey.
- Exit: wars start, run on supply and end; war demand shows in prices; parity holds.
- As built (DESIGN.md §7b "As built: fleets, war and pirates", Draft 56): three placeholder warship classes as full ships; shipyards buying from the market with what they still need on order (prices rise at the yard); supply, blockades and starvation; war and peace from beliefs on goals, defence of invaded systems, battles of paired duels, occupation; basic pirate cells (havens, raids, fencing, upkeep, respawn) with raided traders avoiding the system. Sweep 100/100: wars in 86% of seeds, war goods at yards 122% of peace prices, majors fall in 6% of seeds (cap 15%), pirates neither die out nor take over. The Factions tab shows wars, fleets, pirate cells and war headlines. The player gets a raid notice (banner, `raided` cue, traffic line, map ring) from the approved mock-up. Not in 8c: pirates fighting or being hunted, clans and tolls, fighting back (Stage 14).

#### Stage 8d: Hegemony, coalitions, Federation and Cromdar (split from the old 8d on 2026-11-28)
- **Hegemony score** from people on held worlds, fleet strength, levy income and chokepoints held (currency waits for currencies). Each faction judges others' scores from beliefs; the true score feeds the chronicle and sweep. A faction is **the hegemon** while its true share is at least 50% for a year.
- **Coalitions:** willingness rises with believed hegemony, threat proximity, affinity and desperation. Members fight the hegemon together, do not contest each other, share beliefs and defend each other's invaded systems. Stickiness: a coalition lasts at least 2 years and dissolves only when the believed score falls well below the level that formed it. Embargoes and market closures come later.
- **Internal strife** (§8.1 slow decay, Draft 58): from the day a faction becomes the hegemon, its worlds outside its home region and hub system lose influence weekly, more for a higher score and for each year of strife; strife lasts until its score falls below `strife_until_pct`; a world it breaks away secedes and is closed to that faction for `secession_days`. (Replaces "upkeep rises faster", which never bit.)
- **Federation:** provocation from attacks on its fleets, worlds and pact partners; above a threshold, 30-60 days of mobilisation before its fleets move; its reserve counts as deterrence in others' believed forces. Credit confidence waits for currencies.
- **Cromdar:** war-dependence rising with peace and feeding desperation; targets by plunder value and weakness; manpower (cheaper, weaker ships, bigger fleets); occupation costs (welfare and unrest on occupied worlds); succession by challenge after a lost war or a long weak spell, with leader tilt clamped. War Scrip waits for currencies.
- **Home-region balance** (carried over from 8b: Cromdar 34 worlds to 6 in two years on some seeds): unrest never sheds a home-region world (decided 2026-11-28).
- **Sweep:** §4 criterion 3 (hegemony ends within 20-40 years in at least 80% of seeds where it occurs) and criterion 4 (wars, broken pacts and coalitions per decade inside an agreed band, measured first). A dev-only **test lever** (`sweep --lever hegemon=<faction>`) gives one faction a strong start so criterion 3 is also checked where hegemony is forced; off by default, not part of the seed.
- Factions tab and chronicle show hegemony and coalitions (dev-only).
- Exit: criteria 3 and 4 pass, on natural and levered seeds; AI still cannot reach ground truth; every earlier sweep criterion still passes.

#### Stage 8d2: Holding power (added 2026-11-30)
- Favours (§8.1, Draft 63): a faction in strife spends credits to slow it, at a price doubling each year of strife; sweep columns for favours spent and the richest treasury.
- Exit: criteria 3 and 4 hold on natural and levered sweeps.

#### Stage 8d3: Hoards (added 2026-11-30)
- Administration costs (DESIGN.md §7b factions core, Draft 64): realms spend a share of their surplus that rises with their people.
- Exit: the richest faction ends 100 years with about 10M credits in the median seed; criteria 1, 3 and 4 hold on natural and levered sweeps.

**Order agreed 2026-11-30: 8d3, then 8f, then 8e**, so pirate income, tolls and the Merchants are tuned once, on the final trade rules.

#### Stage 8e: Pirate clans, fates and the Merchants
- Pirate clans (cells merge on contact; winners absorb losers), tolls (pay-and-pass; player-facing, so mock-up first), factions hunting pirate havens.
- Toll stand-ins (DESIGN.md §7b Pirates): a refusal is resolved with the raid roll and standing is a per-clan refusal count; Stage 9 reputation and Stage 14 combat replace them.
- Fates: a beaten major breaks into remnant pirate cells that remember their origin (§7b).
- Built and merged together (tag `stage-08e`); Stage 8 is complete.
- Merchants supplying both sides of a war and their growth compulsion; the Merchants-Cromdar investment loop waits for currencies.
- Exit: the Stage 8 exit above.

### Stage 8f: Planets as places (added by DESIGN.md Draft 61; before Stage 9, whose contracts depend on it)
- Ships are at a planet; 1 game hour between planets of a system; jumps can target a planet (DESIGN.md §5f).
- Trade only at that planet, for every trader: replaces the in-system runs of Stage 6b with real flights, and the planner accounts for them.
- Player commands and the Stage 7 market screen follow (screen change through `/ui-screen`).
- Information stays live for the whole system the ship is in (DESIGN.md §5f).
- Exit: every earlier sweep criterion still passes, hunger above all (in-system trade now takes time); speed and generation budgets met; golden hashes updated deliberately and explained.

### Stage 9: Reputation, contracts and crews
- Contracts are accepted at the posting planet; local ones on every planet, big ones on hubs (DESIGN.md §5f).
- Deeds, tags, opinion layers, alignment, tiers and ratchet drift; contracts generated from real state; NPC crews take jobs on the same rules.
- **Player bot** and the lever test (§4 criterion 6). Run bots as whole careers across seeds and watch whether factions fall more often; if not, loosen the fall trigger a little (DESIGN.md §7b Fates).
- **Owner's choices (2026-11-30, DESIGN.md Draft 69):** built as one piece of work, started only when the owner says so. Contract types, deed tags, memory, news and tiers are in DESIGN.md §5c and §6b.
  - All 400 traders become crews (light records) and **can be killed off**; wages and hiring wait for Stage 16. What kills them and how they are replaced: DESIGN.md §7b Physical pirates.
  - Player bots play four styles (honest hauler, smuggler, one-faction loyalist, opportunist) on the player's own commands.
  - Sim and dev views only: the player screens are designed later, once everything they must show is known. Keep a list of it as the stage is built.
  - The 14.5M median richest treasury is left alone until contract payments have been measured.
  - Parts, in order: physical pirates (DESIGN.md §7b, Draft 70), reputation, contracts, crews, player bot. Hunger and trade limits must hold with ships being lost.
  - **Check first (done):** a commanded trader's departure from a docked system was exempt from tolls and raids (`step_moves` cleared `departures` before `Sim::raids` read it). Confirmed with a failing test and fixed.
  - **Physical pirates (part 1): built** (DESIGN.md §7b "As built (Stage 9 part 1)", Draft 71). Owner's choice (2026-12-05): the sim comes first; player decisions and interactions are chosen once it is done, so the player's escape follows the crews' rule until then.
  - **Reputation (part 2): built** (DESIGN.md §5c "As built (Stage 9 part 2)", Draft 72). Owner's choices (2026-12-05): the deed-tag list as proposed; trading moves standing only a little, killing and contracts most; independent worlds have values of their own.
  - **Contracts (part 3): built** (DESIGN.md §6b "As built (Stage 9 part 3)", Draft 74; planned as §6b "How each Stage 9 type works", Draft 73). Owner's choices (2026-12-06): independent worlds pay from a purse of their market sales; smuggling of banned goods into a rival's world, costing the holder influence; rescue of stranded wrecks from failed escapes; NPC crews take contracts in this part (part 4 is crew records and opinions of ships met); hired freighters left alone. Order: content, boards, beliefs, planner, delivery, scouting, rescue, smuggling, failure, player commands, sweep and chronicle. Exit: every §4 criterion still passes (hunger above all); contracts come from shortages and desires and NPCs take them; standing does not snowball; the hourly trader step costs at most about 10% more.
  - **Crews (part 4): built** (DESIGN.md §5c "As built (Stage 9 part 4)", Draft 76; planned as "Crews' records and opinions of ships met", Draft 75). Owner's choices (2026-12-06): gossip of pirate reports and board summaries between crews that like each other is the Stage 9 effect; the last 500 dead records kept plus notable ones; crews and ships named now from placeholder lists. Order: content; records and names; counters and fates; opinion store and drift; witnessing and alignment values; rescue opinions; gossip; chronicle and sweep reporting; docs and player-screen needs. Exit: every §4 criterion still passes (hunger first); opinions come only from meetings and stay bounded; the whole sim at most about 3% slower; saves grow under 15%; standing does not snowball.
  - **What the player screens must show** (collected as the stage is built; designed later with `/ui-screen`):
    - The escape choice when attacked, asked first or not: run, dump cargo and run, or surrender, with the odds and what each risks (the game pauses). Today the player's crew answers by the AI rule.
    - The toll card: that refusing means the escape choice, the chance of losing the ship, and the 3 days' passage paying buys.
    - What happened in a stop: escaped, dumped and escaped, surrendered, caught (cargo lost), or ship destroyed.
    - Ship destroyed: where the captain woke, what was lost (ship, cargo) and what was kept (credits, charts, memory).
    - Pirate news heard at hubs: which systems, how old the reports are, and when the ship stops steering clear of them.
    - Where pirates were met, by lane (packs sit on lanes, not whole systems).
    - Your standing with each faction and with the worlds you deal with: the tier, how near the next one is, and the deeds that moved it (a faction's view changes only when news of a world reaches its hub, so it can lag).
    - Why a price differs from the posted one: your standing at that world (the quotes already include it).
    - Being turned away: by the world itself or by its faction's blacklist, until when you will not try again, and a new leader lifting a blacklist.
    - Your own alignment (principled or mercenary, merciful or ruthless).
    - The tolls you paid or refused as deeds that factions hear of.
    - Contract boards: the boards of the system you are in, live, and the summaries of distant boards with their age; each contract's task, reward, bond, deadline and who pays (a faction, or an independent world's purse).
    - Illegal contracts called out: smuggling breaks the target world's law, the chance of being caught there (a fleet in the system makes it likely), and the alignment it costs.
    - A contract taken by someone else first, or lapsed (the shortage it was for ended).
    - Your contract under way: what is left to do, where to go next, the deadline, and that abandoning it is breaking the contract (standing lost and the bond with it).
    - Being refused contracts at Marked or worse.
    - Stranded crews: a rescue's deadline is the day the crew runs out; bringing a crew home.
    - Smuggling caught: the goods taken and the deed recorded against you.
    - Your crew's and ship's names (placeholders now; the player will want to name them), and your crew's record: founded, contracts done and failed, tolls paid and refused, escapes, rescues given and received.
    - The crews you have met: their names and ships, what you think of them and what they think of you (the tier), when you last met, and what moved it (deeds seen at a shared planet, a rescue).
    - Gossip: news a friendly crew passed on (pirate reports and board summaries), with who told you and how old it is.
    - Other crews' records and fates (lost, rescued, dead), including notable dead crews.
- Exit: contracts emerge from shortages and desires; reputation does not snowball; the bot tips close factions but cannot carry a dying one.

### Stages 10-12: Remaining factions (one stage per group)
- 10: Collectors and Cyborg Cult (hidden influence, impunity model).
- 11: Crabs, Scientists and Furreedom (conversion, accidents, proxies).
- 12: Transcended and Isolationists (deterrent trigger, sieges), then the **history run**: 50-200 years headless, chronicle, start selection, weird seeds.
- Exit for each: the group's mechanics show in the sweep without breaking the success criteria. Stage 12 exit: **all seven §4 criteria pass** and you read a handful of chronicles.

## D. Player game

**UI from here on:** every player-facing screen follows `UI_DESIGN.md` and is designed with `/ui-screen` (decisions, wireframes, fixtures, then build, audio, verify, critique and playtest, with the user's approval between the design steps). The Stage 7 market and map and the 8c raid notice predate it and are redesigned in 13b.

### Stage 13a: Incidents and crew autonomy (sim)
The ship-sim groundwork the captain's UI needs (DESIGN.md §11 crew, Draft 57). No player UI beyond dev views.
- **Comms:** an internal comms system. While it works, crew decide from the exact ship state; when it is down, from what each has seen. Crew decisions read a crew view built for them (§16 item 3); the combat bot's idle-crew logic moves onto it.
- **Incidents:** a per-ship incident table with cause links (fire spreading, a fire reaching a system, a breach draining a neighbour); ship events carry the incident ID. Unrelated causes stay separate.
- **Crew jobs:** crew pick up fires, breaches, repairs and empty posts by priority without orders; individual orders still override. Spare capacity per department is computed in the sim. NPC crews use the same rules.
- **Escalation forecast:** time to an incident's next escalation, as an expected-value forecast that uses no RNG and changes no state, exposed in the snapshot.
- **Stances:** data (`data/ship/stances.toml`) and a command that sets crew priorities and the combat energy split; bots use them too. Which stances exist stays PROPOSED (`UI_DESIGN.md`).
- **Fidelity by state** (§16 item 1, PROPOSED; decided in this stage's plan): the abstract stepper while nothing is wrong, full fidelity during an incident, combat or boarding, with air and fire parity tests.
- **Fixtures:** the `UI_DESIGN.md` test scenarios as repeatable states in `data/scenarios/`, each with a Rust scenario test and loadable from Godot for screenshots. The calm trading run needs travel (13b); the boarding threat can only show boarders detected until Stage 15.
- Exit: the fixtures give the same incidents, capacity and forecasts every run; parity holds; golden hashes are updated deliberately and explained.

### Stage 13b: Player UI and the contract loop
- First, plan the game's views (the map levels are set in DESIGN.md §5f; still to decide is where the deck plan sits and whether it is the main view) and get it approved.
- A player news view, so the map can explain why things changed (§5f).
- Then each screen through `/ui-screen`: galaxy map, contract board, deck plan, economy drill-down, belief/truth views, alerts.
- Take a contract, plan, travel, deal with hazards on the ship sim, deliver; money and reputation change.
- Exit: **you can play a full contract loop.**

### Stage 14: Combat in the galaxy
- Make refusing a toll and fighting more appealing (owner, Stage 8 playtest: raids are fine for now).
- Encounters from the sim (raids, patrols, escorts) materialise into the bubble and resolve with Stage 3 combat; results write back. Pirate raids (a roll since 8c) become fights for every trader: abstract duels for NPCs, the bubble for the player, so the player can fight back.
- Bubble parity: the same seed with and without a bubble matches across many seeds.
- Exit: you fight sim-generated encounters; bubble parity passes.

### Stage 15: Boarding in the galaxy
- Pod bays and pods, the boarding window, defending against raids, surrender, prisoners in cryo, scrapping by autopilot, Collector and Crab boarding variants.
- Exit: boarding works on both sides inside real encounters.

### Stage 16: Progression and failure
- Death and the clone bay, ship destruction and insurance, captain capture chain, shipyards and ship classes, hiring and wages, legacy summary, soft floor.
- Exit: **first real playtest**: a full early-to-mid game session.

### Stage 17: Platform polish
- Effects tiers (reference PC, 4K scaling), Steam hooks, save compaction.
- Release workflow (tag-triggered, see CLAUDE.md "Releases"); after sign-off, bump to `0.1.0` and tag `v0.1.0`.
- Exit: performance targets met on the throttled profile.
