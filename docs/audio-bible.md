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

Recipes live in `tools/gen_sounds.ps1` (deterministic; regenerate with `.\tools\gen_sounds.ps1`). Cues are mapped from sim events in `godot/scripts/boarding_debug/boarding_audio.gd`. Still to brief: venting and fire ambience, footsteps, doors opening, alarms (need events or room-state sampling first).
