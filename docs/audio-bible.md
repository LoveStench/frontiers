# Audio bible

Brief for audio specialists. All current audio is **placeholder** (synthesised by recipes in `tools/`); all shipped audio is human-made. Sim events map to cues in the UI layer; each feature that adds something the player sees or does adds its cues here.

## Cues
| Cue | Trigger (sim event) | Intent | Placeholder recipe |
|---|---|---|---|
| `shot_officer` | `ShotFired` from the officer | The officer's rifle or sidearm: punchy, confident, the loudest sound in a boarding. Rifle and sidearm should differ in the final set. | Noise burst over a falling 180→90 Hz tone, 35 ms decay |
| `shot_enemy` | `ShotFired` from an enemy | Enemy fire: thinner and more distant than the officer's, so you can hear where danger comes from. | Noise burst, 260→140 Hz, quieter |
| `hit` | `UnitHit` | Rounds landing on a body or shield: short, readable confirmation. | 220→110 Hz tone, 25 ms decay |
| `kill` | `UnitKilled` | A unit goes down: clear and final, not gory. | Falling 300→80 Hz sweep |
| `shield_break` | `ShieldBroken` | The officer's shield is gone: an urgent, unmistakable warning. | Falling 900→200 Hz sweep |
| `reload` | `ReloadStarted` | Magazine change: mechanical, quick. | High noise click |
| `throw` | `GrenadeThrown` | Grenade leaves the hand. | Rising 400→700 Hz sweep |
| `explosion` | `GrenadeExploded` | Incendiary going off and catching: a low boom with a burning tail. | Low noise burst, 250 ms decay |
| `use` | `Used` | Door, airlock control or breaker operated: a soft panel chime. | 520 Hz tone |
| `medkit` | `MedkitUsed` | Healing: reassuring, rising. | Rising 660→880 Hz tone |
| `surrender` | `Surrendered`, `BoardingCleared` | The fight is won: relief, not triumph (Earnest, not ironic). | Rising 440→660 Hz tone |
| `officer_down` | `OfficerDown` | The raid is lost: heavy, final. | Long falling 330→90 Hz sweep |
| `trade_buy` | `Traded` (the player buying) | Cargo coming aboard and credits going out: a short, satisfied two-note chime. Big purchases might later add a cargo-handling layer. | Rising 520→780 Hz tone |
| `trade_sell` | `Traded` (the player selling) | Credits coming in: brighter and slightly longer than buying, so a good sale feels earned. | Rising 780→1040 Hz tone |
| `depart` | `Departed` (the player's ship) | Undocking and engines spooling up for a lane: low, rising, unhurried. | Rising 90→180 Hz sweep |
| `arrive` | `Arrived` (the player's ship) | Docking at the end of a route: the reverse of departure, settling. | Falling 180→90 Hz sweep |
| `trade_refused` | An order refused (the UI's `command_failed` on the trade screen) | A soft "no": noticeable but never harsh, since refusals are common while learning the markets. | Falling 200→160 Hz tone |
| `raided` | `TraderRaided` (the player's ship; Stage 8c) | Pirates hit you on the way out of a system and are gone before you can react: a jolt of alarm and loss, clearly worse than a refusal but not the end of the world (you keep your ship). Should cut through fast-forward. | Falling 140→60 Hz noise burst, 220 ms decay |
| `toll_demand` | `TollDemanded` (the player's ship; Stage 8e) | A clan has stopped you and the game has paused for your answer: a low, level challenge, a voice across an open channel rather than an attack. Must be heard over fast-forward. | Falling 330→220 Hz tone, 300 ms decay |
| `toll_paid` | `TollPaid` (the player's ship; Stage 8e) | You paid and may pass: money gone, a small sour release. | Falling 440→330 Hz tone, 140 ms decay |
| `toll_refused` | `TollRefused` (the player's ship; Stage 8e) | You refused and are running for it: tension rising into whatever comes next (a raid has its own cue). | Rising 220→400 Hz sweep, 160 ms decay |

Recipes live in `tools/gen_sounds.ps1` (deterministic; regenerate with `.\tools\gen_sounds.ps1`). Cues are mapped from sim events in `godot/scripts/boarding_debug/boarding_audio.gd`. Still to brief: venting and fire ambience, footsteps, doors opening, alarms (need events or room-state sampling first).
