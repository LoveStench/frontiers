# Stage 8e: pirate clans and tolls (plan, approved 2026-11-30)

Rules: `DESIGN.md` §7b "Pirates (mechanics)". Screen: the side panel ("Toll B")
on https://claude.ai/artifact/HdxojnBCqxkMvTdv8i9ydq (grey-box; style it with
`docs/design-system.md`). Branch `stage/08e-tolls` from `main`.

## 1. Fix first: setting out is never raided
Found by reading the code, **not yet confirmed by a test**. A commanded
trader's departure from a docked system (`Economy::depart` via
`Sim::apply_trade`) is pushed to `Economy::departures`, but the next hour's
`step_moves` clears the list before `Sim::raids` reads it. Only passing through
is checked for the player; planner departures are fine. Write the failing test
first, then fix.

## 2. Data (`data/fleets/fleets.toml` `[pirates]`)
| Value | Start |
|---|---|
| Toll, % of cargo at base prices | 10 |
| Raid chance after a refusal or on sight, % | 60 |
| Take per lot (existing `raid_take_pct`) | 50 |
| Grudge: chosen refusal / forced refusal | 2 / 1 points |
| Attack on sight at | 6 points |
| Grudge fades | 2 points per 60 days |
| Protection after paying | 3 days |

Integers only. Clan names go in data too (placeholders until the user writes them).
The raid chance for "on sight" reuses the refusal chance (planner's assumption).

## 3. Simulation
- Each current pirate cell becomes a named clan holding, per trader, grudge
  points and protection expiry.
- **A demand is made every time a trader with cargo leaves a system where a
  clan lies in wait**, unless protected or past the grudge limit. This
  replaces the 10% ambush.
- Empty hold: no demand. Credits below the toll: refusal is the only answer and
  counts as forced.
- Events: demanded, paid, refused (chosen or forced), and each raid's cause
  (refusal or on sight).
- The sim computes everything the panel shows: toll, likely loss at paid cost,
  risk wording, can pay, last warning.

## 4. NPC traders
In `sim-ai`: pay if they can afford it, otherwise refuse.

## 5. Commanded trader
The demand is held in sim state until answered. The host will not advance or
unpause while one is pending. Commands: pay, refuse. Bridge exposes both and
the demand in the snapshot.

## 6. Screen
- Side panel; map stays pannable and zoomable; no trading, course setting or
  unpausing until answered.
- Notices for getting away and for being raided (extend the raid banner).
- Placeholder cues (demand, paid, got away) per the audio pass; update the art
  and audio bibles.

## Test states
| State | Setup | Expected |
|---|---|---|
| First demand | 4,120 cr, cargo paid 6,300 cr, no history | Both choices |
| Broke | Same with 310 cr and a toll above it | Refuse only |
| Last warning | One chosen refusal from the limit | Warning shown |
| Protected | Paid this clan a day ago | No demand |
| Empty hold | Nothing aboard | No demand |
| Hunted | At the grudge limit | No demand, raid roll |

## Checks
All of `CLAUDE.md` "Validation", including the sweep. Pirate income roughly
doubles (about 5% of passing cargo today, about 10% in tolls), so watch the
pirate criteria and lower the toll if clans grow too strong. Golden hashes and
the save format change: say why in the commit.

## Not in this stage (8e2)
Clans merging, factions hunting havens, fates, the Merchants.
