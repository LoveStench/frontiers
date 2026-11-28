# Frontiers UI design

Status: draft. Items marked PROPOSED or OPEN need the owner's approval.

## Principles
1. Immediate, actionable information comes first; everything else is one drill-down away.
2. The top-down deck plan is the main view. Alerts are pinned where they happen.
3. Warm and chunky: large readable shapes, rounded panels, plain language, few colours with fixed meanings.
4. Play before embellishment. No decorative captain's-chair chrome until the game plays well.
5. Crew are at least competent. Do not ask the captain to do what crew handle themselves.

## Targets
- PC, keyboard and mouse. Steam Deck and controllers are not targets (DESIGN.md §16).
- Design at 1920x1080 as the minimum, scale cleanly to 4K (decided 2026-11-28).
- Colour, type, spacing and core components: `docs/design-system.md`.

## Attention levels (PROPOSED)
| Level | Meaning | Behaviour |
|---|---|---|
| Critical | Ship, crew or contract will be lost without a captain decision | Auto-pause (configurable), pinned on deck plan |
| Warning | Crew are handling it but may fail, or it uses something scarce | Pinned, no pause |
| Notice | Crew are handling it | Small deck marker and log |
| Log | History only | Log |

## Crew capacity
- A healthy crew handles ordinary problems without the captain.
- Trouble starts when there are too many jobs at once, or crew are too weakened to cover their duties.
- Rank alerts by whether the job will be covered in time, not by event type alone.
- PROPOSED: Critical means a vital job will not be covered in time and the captain must choose what gives.
- PROPOSED: always show spare capacity per department, and warn before it runs out.
- PROPOSED: decisions that risk lives or cargo (e.g. venting an occupied room) always go to the captain.

## Captain's control
- A healthy crew left alone plays in a balanced way and copes with ordinary problems.
- The captain gains an edge by optimising, e.g. prioritising offence.
- Priorities are the main control. The captain can still order individual crew (DESIGN.md §3, §11); stances and priorities set what crew do when not ordered.
- Some choices are always the captain's.
- One stance control sets both power routing and crew priorities, with fine-tuning underneath.
- PROPOSED stances: Balanced (default), Offence, Defence, Escape.
- Fine-tuning sits collapsed under "Adjust". It is introduced later, with a nudge the first time it would have helped, and is never locked behind progression.
- Changing stance resets any fine-tuning, so each stance always means the same thing.
- Saved custom stances: later, only if playtests call for them.
- PROPOSED: every priority shows what it gains and what it neglects, before it is chosen.

## Auto-pause
- On by default only for: a choice that is always the captain's; a vital job that will not be covered in time; the first sign of a new threat (e.g. hostile ship, boarders).
- Everything else flags without pausing.
- PROPOSED: each trigger can be changed in settings.
- PROPOSED: pause once per incident, again only if it gets materially worse.
- Onboarding / first-time experience is built last. No extra learning pauses for now.

## Incidents and cascades
- One root cause makes one incident. Later effects nest under it.
- An incident shows: root cause, current worst effect, time to next escalation, crew response, available orders.
- Spread raises or updates the parent; it does not create a new top-level alert.
- The incident is ranked by its worst child. A fire that reaches a critical system must change the headline.
- Unrelated causes stay separate, even in the same room.
- The Rust sim records cause links. The UI must not guess them.

## Drill-down
Alert -> room or system on deck plan -> cause and detail. Never more than two clicks.

## Test scenarios
1. Calm trading run.
2. One small fire that crew can handle.
3. Same fire with the responder unavailable, spreading.
4. Combat: hull breach, weapon-heat fire and boarding threat at once.

## Pass criteria
Within 5 seconds of seeing a scenario, the player can say:
- what is most urgent, and where;
- what the crew are already doing;
- what they can order, if anything.

## Open
- When does a fire need the captain?
- What standing orders can the captain set?
- What counts as "materially worse" for a second pause?
- Auto-pause basis: DESIGN.md §5e pauses by alert category; this doc pauses by whether a job will be covered in time. Decide while designing and playtesting.
- How the deck plan sits among the game's views (DESIGN.md §15b zoom layers): decided with the views plan at the start of Stage 13b.
