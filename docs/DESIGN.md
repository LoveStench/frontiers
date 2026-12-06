# DESIGN — Frontiers (internal project name)

> Living design document. Status tags: **[DECIDED]** agreed in discussion, **[PROPOSED]** suggested but not yet confirmed, **[OPEN]** unresolved.
> Technology and hard-to-change decisions are in §16; the build order is in `docs/build-order.md`.

## 1. Vision

You captain a small, rinky-dink spaceship in a galaxy that **runs perfectly well without you**. Factions fight, trade, expand and scheme on their own. You take contracts from planets, fulfil them, trade on your own account, earn and lose reputation, and try to make as much money as possible. Your actions, accumulated over time, can tip the balance between factions — but one ship is one ship.

Think: Barotrauma's fully-simulated, physical ship crossed with Starsector/Elite's living economy and FTL-style captaincy. [DECIDED]

### Pillars
1. **The world doesn't need you.** Full autonomous simulation of factions, economies, and other crews. [DECIDED]
2. **Everything is physical.** Gas, water, heat, power, damage live in the ship's compartments, not in abstract health bars. [DECIDED]
3. **Contracts become ship problems.** Galaxy-scale events create ship-scale constraints (see §6). [PROPOSED]
4. **Small actions, accumulating influence.** No single act reshapes the galaxy; many acts, in the right places, can. [DECIDED]
5. **Earnest, not ironic.** Absurd premises, played straight. No winking. [DECIDED]
6. **Same rules for everyone.** The player is effectively a one-ship faction/crew: reputation, money, trade, law and consequences work identically for the player, NPC crews, and factions unless something really needs to differ. [DECIDED]
7. **Sim first, player later.** The simulation must run to completion with no player. Build it first with **test levers** (parameters/commands to push balances), then inject the player. [DECIDED]
8. **No observer effect.** The sim behaves the same in and out of the player's bubble; only the player's *actions* (never presence) change outcomes. Verified by parity tests. [DECIDED]

## 2. Core loop

Take contract → plan (cargo, route, risk, ship config) → travel in real time (pausable) → deal with the sim (raids, hazards, failures, rivals) → deliver / fail → rep & money change → repair, recoup, upgrade crew/systems → repeat. Between contracts, the player trades on their own account and reads the world for opportunity.

## 3. Player role

- **Captain's chair.** Real-time with pause; orders given to crew, who man their stations. [DECIDED]
- **One ship**, upgraded over time (systems, crew). No fleet management. [DECIDED]
- **You are the outfit, not the captain.** The player is the **financier and leader** who hires crew (including the captain) and bankrolls the operation. **Reputation, alignment and money live at this account level**, so losing a ship or captain never resets them. Captains are people: **skilled, worth rescuing**, and replaceable by hiring another. [DECIDED]
- **Hired escorts**: other crews can travel with you or fight alongside you on some contracts. They are real NPC crews from the same sim (wages, rep, loyalty, own motives). [DECIDED]
- **One controlled character: the Security Officer** — used only in boarding (§9). [DECIDED]

## 4. Simulation architecture (design level)

| Layer | Scope | Notes |
|---|---|---|
| Galaxy | Worlds, lanes, factions, markets, pacts, history | Runs always, with or without player. |
| Faction | Drives, temperament, hegemony, relationships, pacts | See §7–§8. |
| Economy | Production chains, goods, prices, shortages → contracts | Contracts are *emergent from shortages*, not a random board. |
| Crews | NPC ships/crews doing the same jobs as the player | Same module rules as the player's ship, simplified. |
| Ship | Compartments, gas, water, heat, power, damage, crew needs | Full fidelity for the player's ship and anything in the player's "bubble". |
| Boarding | Top-down tactical, time-stopped bubble | Galaxy frozen; local ship sim keeps running (§9). |

**Simulation level of detail (LOD):** full fidelity near the player; elsewhere ships/worlds run abstracted but with the *same rules* so nothing cheats. Ships promote to full fidelity when they enter the player's bubble (combat, boarding). [DECIDED in principle]

### Headless validation [DECIDED; criteria below]
The galaxy sim must run **headless** and fast. Standard test: run 100+ simulated years with no player and measure faction survival, price stability, war frequency, regime changes. Second test: a scripted "player bot" to measure how much leverage a given amount of effort buys.

### Headless success criteria [DECIDED]
Run ~100 seeds × 100 sim years. The sim "works" when:
1. **Stability:** no crashes or NaNs; global trade never falls below a floor (~30% of peak); every local collapse has a recorded cause (local famines and collapses are welcome).
2. **Variety:** no single faction wins more than ~40% of runs. A **spread of weak and strong** factions per run is wanted; **not every faction must be present or relevant in every run** (more factions will be added later). **Weird seeds** are sprinkled in and exempt from the variety targets; later they may be **flagged to the player** as an odd galaxy.
3. **Hegemony cycle:** where hegemony occurs, it should end within ~20–40 years in ≥80% of runs; no permanent total control.
4. **Churn without chaos:** a steady flow of wars, broken deals and fate events (collapse, absorption, remnants) within a tuned events-per-decade band (Draft 59: 0.5–6 a decade in at least 80% of seeds, §7b "As built" 8d).
5. **Observer parity:** the same seed with and without a bubble must match on territory, wealth and faction fates **statistically across seeds** (not exact equality per run).
6. **Player-bot lever test:** the player should have a real impact and be able to **tip the scales between close factions**, acting as an **inertia-like force, not a deciding one**. It must **not** be able to carry a dying faction to galactic dominance.
7. **Readability:** you read a handful of generated chronicles as the final check; metrics can pass while the story is dull.

## 5. Galaxy size & structure — RECOMMENDATION [PROPOSED]

**Target: ~60 star systems, ~200 relevant worlds, ~400 NPC ships/crews simulated at abstract LOD.** Treat these as tuning knobs; start smaller (≈30 systems) in development, scale up if performance and legibility allow.

Why this size:
- Large enough that the player is a small fraction of any world's trade flow (a single ship should move well under 1% of a major world's volume), so **big actions have local consequences by default**.
- Small enough to be *read*: the player can build a mental map of regions, chokepoints, and rivals over ~20 hours.
- Cheap for a Rust sim to run quickly and repeatedly for testing.

**Topology matters more than count.** Use a lane graph with ~4–6 regions, clustered systems, and a handful of chokepoints. Butterfly effects come from *coupling*, not size:
- single-source goods (one world makes a key input),
- chokepoints (isolationist fortress worlds sit here, §7.3),
- tipping thresholds (a world flips to water, a pact collapses, a coalition forms),
- pacts that link otherwise distant factions.

**Impact model: damp most things, amplify at fragile points.** Most player actions are absorbed by market depth and redundancy (local, forgettable). A few are amplified because they hit a fragile node. Players can't easily tell which is which — that is the intended difficulty.

## 5b. Economy [DECIDED]

### Rules
- **~24 goods**, thematic rather than realistic. [DECIDED]
- **Worlds produce via industries**: each world has a population and industries that turn inputs into outputs each economic tick. Shortages cause unrest or decline; worlds grow and shrink slowly over decades. [DECIDED]
- **Ships use the same goods as the economy** (fuel, **water for O₂ electrolysis**, repair parts, munitions). Economic shortages hit ships, including the player's. **Crew food and drink are not simulated aboard ships** (cut in 4b); food stays an economy good for worlds. [DECIDED]
- **The military comes out of the economy**: fleets are built and maintained by consuming goods, so war creates real demand and real shortages. [DECIDED]
- **Physical transport**: major trade flows are carried by real NPC ships that can be raided or blockaded; far-away/cold regions may run as abstract flows (LOD). The sim must run indefinitely without the player. [DECIDED]
- **Prices**: simple by default (price per good, stock level, rising/falling trend) with a **drill-down view** exposing full detail (supply, demand, production, flows). Local supply/demand sets price; any one trader moves it only slightly. [DECIDED]
- **Legality is per good, per faction**: legal / restricted / **contraband**. Any good can additionally be tagged **stolen** (see below). [DECIDED]
- **Stolen** is mostly thematic rather than a mechanic: a tag carrying an origin owner, usable for smuggling contracts ("take these stolen goods to X"), fence discounts, and bounties. [DECIDED]

### Currencies [DECIDED]
- **Credit** — the standard stable currency, accepted everywhere. Proposed issuer: the Federation of Sol, so a Federation collapse is a currency-confidence crisis (a deliberate fragile point).
- **War Scrip** — Cromdar's own currency; value tracks Cromdar's war fortunes and is only reliable in Cromdar space.
- **Glacier Marks** (optional — cut if overboard) — the Merchants' ledger currency, accepted by traders at a small premium.
- Everyone else uses credits or barter. Crabs, the Transcended, and (mostly) the Cult and Collectors don't use money.

### Goods list [DECIDED as starting set; to be refined]
- **Basics (4):** Water, Food, Reactor Fuel, Repair Parts
- **Materials (4):** Ore, Ice/Volatiles, Alloys, Chemicals
- **Industrial (3):** Machinery, Electronics, Ship Components
- **Military (2):** Munitions, Arms
- **Luxury (2):** Furs, Luxuries
- **Biological (3):** Medicine, Livestock/Fauna (live), Specimens (preserved)
- **Exotic (3):** Anomalous Tech, Bio-tech, Research Data
- **Water-world (1):** Aquatic Harvest (the specific resource types of Crab-converted worlds may expand this)
- **Illicit (2+):** Narcotics, Organs — plus a **Stolen** tag applicable to any good; strictly contraband items vary by faction.

### 5b-2. Goods production & scarcity [DECIDED]
- **World types (makes / needs):**
  - **Industrial:** makes machinery, electronics, ship components, alloys, repair parts, munitions. Needs ore, volatiles, chemicals, fuel, food, water.
  - **Agricultural:** makes food, furs, medicine. Needs machinery, repair parts, fuel, water.
  - **Mining:** makes ore, ice/volatiles. Needs food, machinery, repair parts, water.
  - **Water:** makes water, aquatic harvest, live fauna. Needs machinery, repair parts. Crab target.
  - **Hub/station:** makes almost nothing itself; handles trade, luxuries and ship services (repair, fuel, shipyard).
  - **Wasteland:** small amounts of specimens, anomalous tech, research data; needs everything else; home of the exotic goods.
- **Scarcity:** common (food, water, ore, fuel); mid (machinery, electronics, alloys, repair parts, chemicals, medicine); rare (ship components, munitions, arms, bio-tech, anomalous tech). Narcotics and organs come from illegal supply chains, mainly in pirate and Cult regions.
- **Starting gaps:** the generator **guarantees each region lacks at least one important good**, so trade has a reason to exist. Food and medicine are never the gap: only farms make them, and a region without farms starved. And a gap may not take away a region's own food or water: of the goods it could lose, a region loses the one with fewest producers among those that leave each staple at or above `staple_cover_pct` (100%) of its own need at mid-range populations, or where it already was if lower; if every choice does harm, the least harmful [Draft 54]. Without this a fuel gap took every mine, and with them most of a region's water.
- **Faction specialities (soft biases, not fixed rules):** Merchants lean luxuries and furs; Cromdar munitions and arms; Federation medicine and research data; Cult bio-tech.
- **Water:** common in most places with a few water-poor regions that depend on water-world imports; never scarce enough to threaten the early game or the starter ship's oxygen. [Tunable.]
- **Depth:** **simple one- or two-step chains** between related goods. **Revisit later**; multi-step supply chains could be an interesting expansion.
- **Perishables:** food, medicine, live fauna and specimens spoil or need special handling, plus hot, radioactive and pressurised cargo (§6). **Not absurdly punishing.**

### 5b-3. Economy simulation (Stage 6) [DECIDED]
All of it is integers and data in `data/economy/`; `headless-runner sweep` checks it over many seeds.

**Goods:** the 19 core goods from the list above. Content may define at most 32 (the sim keeps per-good flags in a 32-bit set; lint enforces it). Exotic and illicit goods arrive with the factions that make them.

**Worlds**
- **Population** is drawn from a range set by the world's type.
- Per million people per day, each type **makes** outputs and **needs** inputs. It also **wants** some goods, which it consumes when it can get them but which hurt nothing when missing. Everyone eats and drinks.
- **Effects of shortage:** a short industry input cuts output, but never below 60%. Only food and water decide whether the population grows or shrinks (slowly; about +1%/year when fed). It grows only while food and water are also **stocked at the full wanted stock or more** (`grow_with_cover_pct`, 100%; half until Draft 60), so a world levels off below what it can be supplied with instead of growing into famine again and again [Draft 53]. At half, people tripled in 100 years against a fixed trader fleet, and big worlds growing on half-empty larders took the food small worlds needed.

**Markets**
- A world wants 45 days of its own use in stock.
- **Price** = base × wanted stock ÷ stock, between 25% and 400% of base. A good the world *needs* can climb to 1000% when short, so shortages of essentials pay traders to fix them.
- A trade is priced at the stock halfway through it, so a big trade moves the price against the trader.
- A world sells only stock **above** what it wants to hold, never what it needs.
- These are the same rules the player will use (§16 item 4).

**Traders**
- There are about **400** (67 per 10 systems). Half are **bulk freighters** that carry only common goods, in a 1500-unit hold, so cheap essentials move even when dearer goods pay more per trip.
- **What a trader knows** (beliefs only, §16 item 3): it plans from its own memory of the markets it has docked at, which is the first piece of the belief store. Each memory holds stock, wanted stock and which goods the market needs.
- **Planning:** it assumes each remembered market has kept consuming since it was seen, and estimates the price on arrival with the public price rule. Old sightings are trusted less (2% a day, never below 50%).
- **Options**, each scored as profit per hour of the whole trip:
  - buy here and carry to the best remembered buyer;
  - **buy at one planet here and sell at another of the same system** (Stage 6b; real flights since Stage 8f, §5f): scored at today's prices over the flight and a dock period, plus the flight to the first planet if it is not there yet. The player can make the same run by hand;
  - head empty to a remembered glut when nothing here is worth buying;
  - explore a random neighbour (10% of the time, or when nothing is known).

**Generation additions**
- **Starting gaps:** each region loses the important good it has fewest producers of (machinery, repair parts, fuel or electronics; not food or medicine), among those that leave its own food and water no lower than 100% of its need (Draft 54; see §5b-2).
- **Supply rule:** the galaxy must make at least 125% of every need at mid-range populations.
- **Food rule (Stage 6b, Draft 54):** every world is within `food_hours` (48) of a world that makes food. After the gaps, the generator turns a world in the system farthest from food into a farm until the rule holds. Worlds more than about two days from food starved whatever traders did (in the Stage 6b diagnosis, 45% of worlds 48–96 h away and 91% beyond 96 h were hungry at least a tenth of the time, against 2% within a day).
- **Water rule (Draft 68; numbers PROPOSED):** for every system with worlds, the worlds within `water_hours` (24) must together make at least `water_near_pct` (100) % of the water they need at mid-range populations. After the farms, the generator retypes worlds, driest system first, choosing the change that costs the fewest important goods and then adds the most water; never a farm, hub or water world, nor one that leaves a region without its gap. Before it, 28 of 21,086 worlds over 100 seeds were thirsty for a tenth of their first ten years (one system in seed 21 for 98%); with it, 2 are. 125% would end it entirely but costs 15% of industrial worlds against 10%.
- That makes 12 rules.

**Sweep criteria** (§4 criterion 1), measured over 50 years:
- no population collapse;
- galaxy trade never below 30% of the highest **30-day** trade reached so far, after a month's warm-up (weekly totals are too lumpy with 1500-unit loads);
- shortages still starting after year one;
- **people rarely go hungry** (Stage 6b, Draft 54), counted after year one: each seed at most 2% of world-days hungry and no world hungry more than 25% of its days; the median seed at most 0.5% and its worst world at most 10%.

**Result:** 100 of 100 seeds pass; over 100 years too since Draft 60 (worst world in any seed hungry 5.5% of its days). After Stage 6b the worst world in any seed was hungry 12.7% of its days and the hungriest seed lost 0.2% of world-days (from 49.8% and 1.8% on the median seed before).

**Generation-time budget (sweep):** the dev-PC sweep budget is **≤12 min for 100 seeds × 100 years** (raised from 10 in Stage 6b, when in-system runs made traders plan about 12% more often).

**Cost and threading:** the strategic hour runs in three phases: every trader moves (docking and selling) in order; every planner due to plan works out its plan against that state; the plans are carried out in trader order, with buys clamped to what is still spare. Making a plan reads shared state and changes only the trader's own RNG stream, so plans are made on a small thread pool (at most 4 threads) with results identical to making them one by one (§16 item 1: deterministic parallelism, ordered reduction). The headless sweep plans serially because it already runs one sim per core. On the throttled profile the whole sim reaches about 19,800 hours/s (after Stage 6b; 21,300 before in-system runs) against 18,980 (the 14,600 budget with the 1.3× reference-CPU margin); see `docs/performance.md`.
### 5b-4. Player trading (Stage 7) [DECIDED]
The player is a trader like the NPCs (§16 item 4): the same hold, markets, prices, travel and memory rules. The only difference is the **input source**: NPC traders are driven by the planner, the player's by commands from the UI. A test drives a command-piloted trader with the planner's own choices and checks it matches an NPC exactly.

- **Planets (§5f, Stage 8f):** the ship is at a planet, trades only there and takes 1 game hour to fly between a system's planets.
- **Mixed hold for everyone.** A hold carries several goods up to its capacity (in units). NPC planners still buy one good per run; the player can mix.
- **Commands:** buy or sell an amount of one good at the planet you are at; travel to a system, or a planet of it (along your charted lanes, or one lane into the unknown); stop at the next system. Trades and departures take effect at once, even while paused. Outside a bubble the galaxy clock always rests on an hour boundary, so a departure is stamped at the current hour and the hourly time model is unchanged.
- **Same market rules as NPCs:** you can buy only stock above what the world keeps (45 days of use); a trade is priced at the stock halfway through it; a world buys only goods it wants or needs.
- **Memory:** every trader (NPC or player) writes down the markets of a system as it **leaves**, after its own trades there. A command-piloted trader never sells or plans on its own when it docks.
- **Charts (§5d):** every trader has a chart of systems. NPC traders start with the whole galaxy charted (they have flown it for years); the player starts with the starter region. Docking at or passing through a system charts it. A lane from a charted system to an uncharted one shows, with its hours, as leading to an unknown system. Routes run over charted systems only, except that the last hop may enter an unknown one.
- **Start:** docked at the starter region's capital with the regular hold and starting credits from the trader tuning. The player remembers more markets than an NPC (`[player] memory` in the data).
- **What the player sees:** live prices only in the system they are docked at; everywhere else their own sightings, aged, with the same on-arrival estimate the NPC planner uses. Each system keeps a short list of recent trades (any trader), which the market screen shows for the system you are docked at, so you can watch other ships move prices.
- No fuel, upkeep or crew wages yet; they arrive with the ship economy.

## 5c. Reputation, alignment & news [DECIDED unless tagged]

### Pipeline
**Deeds** (tagged by what they were) → **news** travels physically → each entity **remembers** what it learned → its **opinion** of you comes from its own values applied to those deeds. Same rules for the player, NPC crews and factions.

### Layers [DECIDED]
Opinion is layered: **faction → system → world**, each acting as a modifier on **individual crews/characters**, who also hold their own opinion of you. Rough split of authority:
- *Faction standing* drives fleets and patrols.
- *World standing* drives port access, markets, local contracts.
- *System standing* sits between them (local law and patrols).
- *Individuals* add a personal modifier.
- **Who remembers (Draft 69) [DECIDED]:** factions and worlds, plus a crew only about ships it has met. System standing is worked out from its worlds, not stored.
A world may love you while its faction hates you; each layer controls what it actually controls.

### Alignment [DECIDED]
- Two axes: **principled ↔ mercenary** and **ruthless ↔ merciful**. Every crew (player and NPC) has them.
- It is **mechanical, not just flavour**: each deed carries tags; each faction/entity has **values** (weights over tags). The same deed raises standing with one entity and lowers it with another.
- Alignment is the **running summary of deed tags**: repeated actions strengthen it, opposite actions reverse it (with inertia, so one act doesn't flip it).
- **Deed tags (Draft 69; list DECIDED in Draft 72):** aid, trade, smuggle, betray, kill, spare, rescue, raid, pay tribute, defy, break contract, explore. Tags and each faction's weights are data, and a missing weight counts as 0, so a new tag changes nothing until something earns it and someone weighs it. Earned from Stage 9 part 2: trade, aid, pay tribute, defy; with contracts (part 3): smuggle, explore, rescue, break contract; with combat (Stage 14): kill, spare, raid, betray.
- **Weights by layer (Draft 72) [DECIDED]:** a world weighs deeds with its controller's values; an independent world uses a separate set of values in data.
- **Desperation:** a desperate faction concedes its values to varying degrees (discounts value-misaligned deeds, accepts pacts with normally disliked parties). [DECIDED in principle; mechanism PROPOSED: a desperation scalar from threat vs strength/resources scales how much value mismatch is tolerated.]

### News [DECIDED]
- **Every deed needs a carrier (Draft 69):** nothing is known at once, not even public acts. With no surviving witness, no one hears.
- **Any witness who survives can carry news.** Killing all witnesses suppresses it (a valid tactic; ties to Collector "impunity").
- News travels by ship to a **hub node** of the faction (replaces "homeworld"; Pirates and Crabs lack a single capital). Once it reaches a hub it is **instantly known faction-wide**. This builds in a delay. **As built (Stage 8a, Draft 53):** ships carry their market sightings (stock, population, shortages with the day seen); any ship that docks at a faction's hub hands over whatever is newer than the faction knows, and a faction watches its own hub system every day. A change in a world's shortages since the last sighting becomes news heard, with the day seen and the day learned. Since Stage 8c (Draft 56) sightings also carry each faction's fleet strength in the system, so factions judge rivals' forces from news too. Witnessed events (battles) and interception are still to come.
- Factions react to world events with the same delays. [PROPOSED] Couriers/news ships can potentially be intercepted.

### Opinion tiers & drift [DECIDED]
- A numeric value underlies each opinion; crossing thresholds changes the player-facing label.
- Negative ladder: **neutral > Unwelcome > Marked > Anathema** (prices worsen → you're hunted → blacklisted / attacked on sight). Positive ladder: **neutral > Welcome > Honoured > Kin**. [DECIDED structure; names provisional, change anytime.] Factions may later override labels with their own flavour (e.g., the Cult's "Observed" / "Marked for Harvest") over the same underlying tiers.
- **In Stage 9 (Draft 69) [DECIDED]:** falling tiers bring worse prices, then refused contracts, then refused docking. Being hunted waits for Stage 14.
- **Ratchet drift:** values drift toward neutral over time but **never back across the threshold of the tier reached**. Pushed into *hated*, the value drifts back to the *hated* threshold and stops (does not recover to *disliked*). Leaving a faction alone helps you return; good deeds are partly forgotten but not erased. Applies in both directions. Factions remember.
- **Blacklist:** a faction may blacklist you if pushed too far. Not working with a faction is also their decision to make. A blacklist is **not permanent**: it can be lifted only by something extraordinary (leadership change in the faction, or a huge service), rare but possible. [DECIDED — if "drop it" meant dropping blacklists entirely, revisit.]

### What reputation unlocks [DECIDED]
Better prices, access to that faction's tech, more/cooler contracts, better rewards, higher trust, **assistance in fights**. Low rep is the opposite. Access, not artificial difficulty locks.
- **Cost side** (to counter snowballing): spillover enemies via affinity. **Favours are cut** [DECIDED].
- **As built (Stage 9 part 2, Draft 72; numbers PROPOSED, in `data/factions/reputation.toml` and each faction's `values` in `factions.toml`):**
  - **Who holds standing:** every crew, the player's included, has a standing with each faction and each world, a whole number from -1000 to 1000. Tiers at 100, 400 and 800 either side. A crew is identified by its crew, not its ship slot: a planner's replacement crew starts with no standing, while the player's captain keeps theirs after losing a ship.
  - **Deeds:** each deed moves a holder's standing by the tag's size x the holder's weight / 100. Away from neutral the gain shrinks as standing nears the end of the scale, and stops at the tag's ceiling (trade 150, so trading alone reaches Welcome, never Honoured). Deeds earned so far:
    - every trade (buying or selling): `trade`;
    - selling a world a good it needs and is short of: `aid`;
    - paying a pirate toll: `pay_tribute`;
    - refusing one: `defy`.
    A deed also moves the doer's alignment.
  - **News:** a world reacts at once to deeds on its docks and logs them for 60 days. A faction hears a world's deeds when news of that world reaches its hub: a ship carrying a sighting of the world dated d brings every deed logged there before day d, and a faction watches its own hub's worlds daily. Deeds in space are told by the crew that lived through them, at the next world it docks at. A planner's crew lost with its ship takes what it had to tell with it.
  - **Spillover:** a faction hearing of a deed done in another faction's world adds that faction's change x its affinity for it / 100 x 50 %.
  - **Drift:** standing drifts 1 a day toward neutral but never back across the threshold of its tier.
  - **Effects:**
    - A world's tier moves its prices for the crew: +10 % at Marked, +5 % Unwelcome, -2 % Welcome, -4 % Honoured, -6 % Kin. Buying costs more and selling earns less when positive. The player's quotes include it.
    - Anathema with a world, or with the faction holding it (a blacklist), means the world turns the crew away: no trade there.
    - A crew learns it has been turned away by arriving, and plans no trade at that world for 120 days.
    - A new leader lifts each of the faction's blacklists with a 25 % chance (back to Marked).
  - **Not yet:** planners pricing their own standing into plans (they plan at posted prices and pay or earn the adjusted ones).
- **Crews' records and opinions of ships met (Stage 9 part 4, Draft 75) [DECIDED; numbers PROPOSED, in `data/crews/`]:**
  - **Records (light):** every crew, the player's included, has a record: a crew name and a ship name (from placeholder word lists in `data/crews/`, drawn on the crews' own RNG stream; a crew gets a new ship name when it starts over in a new ship), the day it was founded and where, counters (contracts done and failed, tolls paid and refused, escapes, rescues given and received), and its fate (lost where and when, rescued and by whom). A crew lost and not rescued is dead; its slot's next crew gets a new record.
  - **Dead records kept:** the last 500, plus notable ones (a crew that rescued someone or finished 10 or more contracts). Dead crews hold no opinions.
  - **Opinions of ships met:** each living crew keeps a short list (at most 16) of other crews: a value on the standing scale, its tier (the same tiers as standing) and the day they last met. A new entry pushes out the weakest (the oldest on a tie). Values drift toward neutral with the same ratchet as standing.
  - **How opinions form (only by meeting):**
    - *Witnessing:* a crew docked at a planet sees the notable deeds another crew docked there does (the tags listed in data: aid, smuggle when caught, defy, pay tribute, break contract, rescue; never trade). Deeds in space are told at the next planet the crew docks at, so crews docked there hear them from the crew itself.
    - *Taking part:* a rescued crew likes the crew that carried it home.
    - *Values from alignment:* a crew weighs each tag by a base weight plus its alignment on each axis (both in data): a principled crew dislikes smuggling and broken contracts, a merciful one values aid and rescue. The size of a move and its ceiling are the tag's (as for standing). The player is judged the same way.
  - **Gossip (the Stage 9 effect):** when a crew docks at a planet, it and each crew docked there that it likes, and that likes it back (both at Welcome or better), swap their freshest pirate reports (systems they steer clear of, until when) and board summaries (each sighting's board, with the day it was seen). Crews that dislike each other share nothing. Only these two kinds of news, so market knowledge still travels by ship alone. Watch item: faster pirate news must not empty routes and starve worlds.
  - **Not yet:** opinions changing prices, help in fights or who hires whom (Stage 14 and later).
  - **As built (Stage 9 part 4, Draft 76; numbers PROPOSED, in `data/crews/crews.toml` and `names.toml`):**
    - Crews meet rarely, so a crew's opinion moves by 3 times a tag's standing size (`size_pct` 300), and drifts one point every 30 days (`drift_days`). With the standing rates (1 a day, same size) opinions vanished within a week and no crews ever gossiped.
    - Opinions are kept by trader slot: a slot's new crew starts with none, and a rescued crew keeps its own. Records are kept by crew id.
    - A board summary heard in gossip is kept beside the crew's own sightings (at most one per world it remembers, dropped once its own sighting is newer), so market news still travels only by ship.
    - Measured (seed 1, 50 years): about 3,300 opinions held by 403 living crews (two in five at Welcome or better, hardly any hostile), 4,200 pairs gossiped; the save is 12 % larger. Across seeds gossip ranges from a few dozen to 96,000 pairs in 50 years. The whole sim costs about 3 % more an hour in its own work, and about 5 % in all, because gossip changes the history (throttled 17,230 hours/s against a 14,600 budget).
- **Snowball brakes (Draft 72) [DECIDED]:** trading moves standing only a little; deeds that cost or risk something (killing, contracts and the like) move it most. Three brakes: each tag has a ceiling it cannot push standing past (trade alone reaches Welcome, never Honoured); gains shrink near the top of the scale; and standing gained with one faction spills onto the others through their affinity for it (its rivals cool). Watch item: the headless "player bot" test must show standing doesn't snowball unchecked.

### Contracts [DECIDED]
- Posted by **worlds and factions** from real needs (shortages, threats, goals), paid from their budgets. NPC crews take jobs from the same boards, so a job taken is gone.
- Anatomy: objective, deadline (game days), reward (credits/goods/rep), failure/abandon penalty (may include a **bond**). Clients **do not lie**: the cargo and terms are visible, so you can **see an illegal haul and recognise it before accepting** (illegal contracts are flagged, §6b).
- **Flavour quests** (attack enemy factions, transport key NPCs, rescue stranded crews) must be **backed by real sim entities**: a stranded crew is an actual disabled NPC ship; a key NPC is an actual character travelling. No purely scripted quests.
- **Player-posted contracts / hiring NPC crews:** deferred to later (the player isn't part of a faction).

## 5d. What the player knows [DECIDED]

- **Start:** your **starter region is charted**; the rest of the galaxy is increasingly unknown, with rumours at the edges. You expand your map by exploring, buying charts or trading information. Factions start with their own known maps (the Federation and Scientists know more than most).
- **Every fact has an age and a confidence.** Prices, faction strength and war outcomes elsewhere show as "last seen N days ago" with a confidence level; old information greys out. **NPC factions run on the same stale beliefs.**
- **No deliberate misinformation for now** (on the maybe shelf). Factions don't fabricate reports; news can still be late, partial or **suppressed**, and estimates can still be wrong.
- **The chronicle records the truth.** After a run, or in a history view, you can see what actually happened next to what everyone believed. A **dev-only god view** exists for testing and is not part of normal play.
- **Visual language:** belief and truth must be **visually distinguishable** (live/observed versus believed/stale).

## 5e. Time & pacing [DECIDED unless tagged]

- **Real-time with pause.** About 1 real minute ≈ 1 game hour at base speed, with three higher speeds for travel (~3×, ~10×, fast-forward). A neighbouring system is ~6–24 game hours away; a cross-region trip is ~5–10 game days; a flight between planets of one system is 1 game hour (§5f). [To be tuned in play.]
- **Mode-based time scale:** travel is compressed; **combat and boarding run ~1:1** (game seconds = real seconds). It is the same underlying sim with the scale changing by mode; alarms drop you to normal speed. Abstract/NPC engagements use the same math (observer rule).
- **Runs are indefinite.** **History compresses and simplifies the further out it is.** A typical playthrough covers ~10–30 game years (≈1 game year per 1–3 real hours).
- **New-run config includes *when* you start in the galaxy's history.** [PROPOSED] Keep checkpoints from the pre-history run and offer interesting moments (e.g., Cromdar rising, Federation cracking) as start options.
- **Orders can be given while paused** (FTL-style). Anything that needs player attention pauses, with **configurable alert categories** (fire, breach, boarding, news, contract deadlines) and **stacking** of events that land close together to reduce popups.

## 5f. Planets and the map [DECIDED unless tagged, Draft 61; being somewhere built in Stage 8f, the map levels are Stage 13b]

### Being somewhere
- **Your ship is at a planet**, not just in a system. A **planet** here is any world of a system, stations included.
- **Flying between planets of one system takes 1 game hour** (about 1 real minute at base speed). It fits the hourly strategic tick (§16 item 1). Lanes between systems stay at 6–24 hours.
- **A jump to another system can target a planet**, so arriving needs no extra flight. The lane takes the same time whichever planet is picked.
- **You buy and sell only at the planet you are at.** Goods are never sent to or from another planet remotely.
- **You accept a contract only at the planet that posted it.**
- NPC crews follow the same rules (pillar 6, §16 item 4).

**As built (Stage 8f, Draft 65):**
- A docked ship has a planet; a flight between two planets of a system takes `flight_hours` (1) in `data/economy/economy.toml` and is not a lane departure, so pirates cannot raid it and it carries no news.
- With no planet chosen (stopping short, or a route with none picked) a ship arrives at the system's **port**: its hub world (the most populous, if several), else its most populous world. NPC traders and the player start at ports.
- **NPC traders** see the whole system live and buy only where they are. A run that starts at another planet here is scored with the flight and dock time added, and the trader flies there first. Cargo is sold only at the planet it was bought for, or wherever the planet buys it if it was bound for another system. They wait 6 hours at every stop.
- **The player** trades at their planet only; the market shows every planet of the system as a tab with live prices, and another planet's tab offers the flight. The map's system panel picks the planet to arrive at.

### What planets offer
- **Every planet:** a market for what it makes and needs (§5b-2) and its own local contracts.
- **Hub worlds only:** shipyards, major repairs and the big contracts. Not every system has a hub, so reaching one takes planning.
- If fuel becomes a running cost, basic refuelling must be available beyond hubs so a ship cannot be stranded.
- Factions' warship yards (§7b, the most populous world of the hub system) stay where they are for now, hub world or not.

### Map levels
Three levels, moved between with the **scroll wheel**:

| Level | What it is for | What it shows |
|---|---|---|
| **Territory** | The state of the faction war | Very low detail: territories; each faction's health and your standing with it; selecting a territory gives a few health measures. Only a very selective view of what you can do there: very large or very profitable contracts, and deliveries you owe there. |
| **Local group** | Planning what is within reach | Enough about each system to decide what to buy and where to sell, pick a contract, plan deliveries a short to early-middle term ahead, and understand why things have changed. |
| **System** | Choosing a planet; the most detailed level | The planets, your ship and other ships going about their business, in reasonable detail. Ship-to-ship combat is fought at this level. |

- **Zooming in** goes to whatever is under the mouse. **Zooming out** keeps the place you came from in focus. **Opening the map from any other screen** focuses your ship. A **Centre on ship** button returns to it. The wheel over a side panel scrolls the panel instead.
- A contract seen from a distance shows **where it is posted, what it pays, its deadline and how old the news is**; it may be gone when you arrive. How far news of contracts travels follows §5d.
- Everything away from where you are is belief and shows its age (§5d).
- The local group covers about five days' travel around its focus; tune in play.
- Trip planning starts as an ordered list of stops with notes, with no automatic route finding.
- Explaining why things changed needs causes recorded by the sim and delivered to the player as news (§5c). It must never be guessed by the UI.
- **Information is live for the whole system you are in**, including the prices of its other planets; trading there still means flying there (a price can move during the flight).
- [OPEN] How the ship's deck plan sits among these views (§15b).

## 6. Contracts & the ship [DECIDED; generation in §6b]

Contract types seen so far: **deliveries, exploration, smuggling, fauna capture**, escort/convoy, rescue (crew taken by Collectors), reversal-device delivery (water-world conversion), bounties, faction-specific work.

Every contract should be a set of *constraints on the ship*:
- **Deliveries** may be perishable, hot, radioactive, pressurised → life support / power / cooling problem.
- **Smuggling** → hide cargo from scanners via compartments, heat signature, power draw.
- **Fauna capture** → something alive and angry loose in ducts and atmosphere.
- **Exploration** → radiation, debris, bad nav data against hull and shields.
- Contracts arise from shortages (§4) and can be taken by other crews — a taken job is a gone job.

### 6b. Contract generation [DECIDED]
- **Source: real sim state.** A shortfall (stock below threshold), a faction logistics gap or a recent event (raid, blockade) posts a contract if no NPC crew is covering it. **Desire-led contracts** also exist: a faction that hates another may request a raid to weaken it, or ask for help for an ally in peril. NPC crews take these too, based on their inclinations.
- **Competition:** NPC crews take the same contracts, and a contract can be taken before you arrive. **Call out** when a crew has targeted one and will get there first; **tell the player** when a contract was taken before them, and offer the option to **intercept the other crew**. Show a contract's age.
- **Core types (for now):** delivery, escort, exploration, smuggling, fauna capture, rescue, combat (hunt a pirate, defend a convoy). Flavour quests (key-NPC transport, strike missions) are the same templates with different parameters.
- **Types in Stage 9 (Draft 69) [DECIDED]:** delivery, exploration, smuggling and rescue. Combat and escort wait for Stage 14, fauna capture for ship hazards.
- **How each Stage 9 type works (Draft 73) [DECIDED; numbers PROPOSED, in `data/contracts/contracts.toml`]:**
  - **Boards:** every world has a board, posted to daily from real state; hubs also post the big contracts. A contract is taken down once its deadline cannot be met. Crews see the boards of the system they are in live; sightings carry a summary of each board with its age (§5f). Accepted only at the posting planet; first to accept takes it.
  - **Who pays:** a faction pays from its treasury. An **independent world has a small purse**, filled by a share of its market sales, and pays from that.
  - **Delivery:** posted from a world's shortfall. The goods enter its stock; the reward is the market price plus a premium. Earns `aid` with the poster; big (hub) contracts count as several deeds and take a bond.
  - **Exploration (scouting):** a faction posts for fresh news of a system it knows least about, often a rival's border. Done when a sighting of it newer than the posting reaches the faction's hub, through the existing news. Earns `explore`.
  - **Rescue:** some ships lost in a failed escape become **stranded wrecks** for a while instead of being destroyed. The crew's faction posts a rescue; a crew brought back restarts at once instead of after 90 days; unrescued, it is lost as before. Earns `rescue`.
  - **Smuggling:** each faction **bans some goods** (data). A rival of a world's holder pays to get banned goods into that world; each delivery that lands takes a little of the holder's influence there. A faction fleet in the system makes being caught likely; a caught smuggler loses the cargo and the holder records `smuggle` against them.
  - **Failure:** a missed deadline or an abandoned contract is a `break_contract` deed and loses any bond. A world refuses contracts to a crew at Marked or worse.
  - **Takers:** NPC crews take contracts from part 3, weighed against trade runs from their beliefs. Factions' hired freighters (§7b Merchants) stay as they are for now; they may become hub contracts later.
- **As built (Stage 9 part 3, Draft 74; numbers PROPOSED, in `data/contracts/contracts.toml` and each faction's `banned` in `factions.toml`):**
  - **Money:** a reward is set aside when a contract is posted and goes back to the payer if no one does it. A faction pays from a **contract fund** filled each day with 5 % of its levy, up to 10 days of levy, and never below its reserve; its hub posts first and local deliveries take what is left. (Paying from everything above the reserve emptied treasuries: the richest median fell from 5.4M to 115k in 50 years, hubs went unguarded and a clan camped at one for years. A 15 % fund still took most of what factions save, which is about 3 % of the levy, and fewer worlds changed hands.) An independent world's purse takes 3 % of what traders earn selling to it.
  - **Local deliveries:** each day every world posts for goods it needs and is short of, two open at a time, up to 300 units and what it lacks, due in 20 days. Reward: 40 % of the base value over the market price the goods fetch on delivery (100 % while its people are hungry). An untaken one lapses when the shortage ends. Earns `aid` at the world.
  - **Hub contracts:** each faction posts at its hub's port while it holds it, chosen in `sim_ai::posting` from its beliefs only:
    - a **big delivery** (two open at most) to the nearest world it believes it holds, outside the hub's system, that it has heard is short: due in 40 days, a bond of 25 % of the reward, three `aid` deeds;
    - **scouting** (one open) of the nearest world it holds no news of, or news 60 days old of a world not its own: 1,500 credits, 40 days;
    - **smuggling** (one open) of 20 units of a good banned by a faction it dislikes into that faction's nearest world: 200 % of the base value, 40 days. Bans so far: the Federation and the Merchants ban arms, Cromdar luxuries; bans apply only to smuggling (legal markets still trade those goods).
  - **Rescue:** a planner ship lost to pirates leaves its crew stranded in the wreck half the time, for 30 days. A faction hears of a wreck when a ship docks at its hub with a sighting of the wreck's system taken since (or the wreck is in the hub's system); the nearest faction that has heard and weighs `rescue` above 0 posts a rescue for 5,000, due the day the crew runs out. The rescuer picks the crew up in that system and brings it to the posting world, where it restarts at once with its credits and memory.
  - **Doing the work:** a crew takes a contract only at the posting planet, first come; the planner takes one when it pays more per trip hour than its best trade run, from what the crew knows (a smuggler prices in the chance of being caught from the forces it last saw). Contract cargo is not sold elsewhere. Deliveries are paid on delivery (the goods are sold into the world's stock); scouting, rescue and smuggling are paid on return to the posting world, earning `explore`, `rescue` or `aid` there. A crew more principled than 200 will not smuggle.
  - **Smuggling caught:** 50 % with a fleet of the holder in the system, else 5 %. Caught: the goods are taken, the world records `smuggle`, and the contract fails without a `break_contract`. Landed: the holder loses 5 influence at the world, and the smuggler's alignment moves by `smuggle`.
  - **Failure:** out of time is a `break_contract` deed at the posting world and loses the bond to the payer. A taker lost with its ship fails quietly. Abandoning (the player's order) is breaking the contract.
  - **Refusal:** a world gives no contracts to a crew at Marked or worse with it.
  - **Board news:** a ship leaving a system writes down how many untaken contracts of each kind every board there held; the summary travels and ages with its sightings. Crews choose only from the boards where they are docked.
  - **Player:** orders `Take` (at the posting planet) and `Abandon`. No screens yet.
  - **Results (gate: 100 seeds × 100 years, judged also at 50, and Cromdar- and Merchants-levered at 60):** all pass. Worst world hungry 207 per mille of days over 100 years and 175 over 50 (limit 250). A median seed over 100 years posts 50,700 contracts; 26,000 are taken, 23,600 done, 1,900 failed, and 62 smugglers are caught. Strandings are rare, because trade ships are seldom lost: at most 2 crews are rescued in a run. Standing does not snowball: honoured or kin is 0 per mille at the median and 69 at most. The richest treasury median is 2.2M at 100 years. The whole sim costs 6.7 % more an hour (55.6 against 52.1 µs throttled; 17,972 hours/s, floor 14,600).
  - **Not yet:** NPC crews planning trips to distant boards they have news of; rewards priced by route danger; contracts chaining; hired freighters as hub contracts; crews' opinions of ships they met (part 4).
- **Why take one over trading (Draft 69) [DECIDED]:** it pays well (above market) and earns standing with factions. Later: unique rewards, items that upgrades require, and narrative pieces.
- **Pricing:** reward comes from need urgency and the poster's desperation, plus risk (route danger, cargo legality). Desperate posters pay more.
- **Terms:** deadline, failure terms (reputation cost, possible penalty) and requirements (cargo condition, ship constraints, standing). A contract is **taken down if its deadline becomes impossible to meet**. **High-value contracts require a deposit/bond** (waived by the soft floor, §10b) and **push the sim harder in their direction than normal**: a decent bonus, not a large one.
- **Consequences are real:** delivered goods enter the world's stock; failure leaves the shortfall. Contracts can chain (a rescue leads to an escort).
- **Legality and moral cost:** smuggling, selling prisoners and some combat work carry alignment effects and faction-specific legality, via the existing axes. **Illegal contracts are called out** to the player.
- **Visibility:** a manageable board, filtered by what you know and can reach; the sim may generate many more than you see. Every planet posts local contracts and hub worlds post the big ones; you accept at the posting planet (§5f).

## 7. Factions

### 7.0 Tiering (sim depth) [PROPOSED]
- **Major powers** — full economy, military, expansion: Federation, Merchants, Cromdar, Pirates.
- **Single-drive expanders** — one dominant mechanic each: Collectors, Crabs, Cyborg Cult.
- **Wildcards** — simpler state, mostly event generators: Scientists, Furreedom, Transcended, Isolationists.

Each faction has a **drive** (what it wants), a **temperament** (how it pursues it), and a **dominance regime** (what the galaxy looks like if it wins). Players may *prefer* a regime for their playstyle — but maintaining dominance takes upkeep (§8).

### 7.1 Major powers

**Pirates** — *drive: take from others.* Piracy is both an **idea** (any crushed faction with the inclination may turn to it) and a set of **innate clans**. Small by default; hit weaker targets, but appetite grows with size. When clans meet they fight; winners absorb losers. Will work for anyone with coin (mercenaries/privateers). *Regime if dominant:* extremely violent space; trade thin; salvage/escort/arms pay well. Mechanics in §7b. [DECIDED]

**Federation of Sol** — *drive: exploration, diplomacy, peace.* Impressive firepower, used as a last resort. Weakness: slow to react, exploitable. Star Trek energy, played earnestly. *Regime if dominant:* safer space, easier exploration/ecology; smuggling and piracy contracts dry up. [DECIDED]

**Merchants of the Glacier** — *drive: money and ever-expanding growth.* From a harsh glacier world: love fur; ships can weather any climate. Trade with everyone; fight only when it pays. *Regime if dominant:* monopoly pricing and tariffs, but safe lanes. [DECIDED]

**The Brutal Regime of Cromdar** — *drive: war and domination.* Pure wartime economy; **needs conflict to function** (self-limiting by design). May use Pirates as privateers; may partner with the Cyborg Cult to bulk out forces. *Regime if dominant:* conscription, standing fronts, huge arms demand. [DECIDED]

### 7.2 Single-drive expanders

**The Collectors** — *drive: catalogue (kidnap) every living thing, including you.* Cooperate with others only as a means to that end. Will steal crew/fauna/other factions' people **whenever they judge they can get away with it, even when weak** → model as *perceived impunity*. A Collector boarding captures crew instead of killing them (→ rescue contracts). *Regime if dominant:* populations quietly vanish. [DECIDED]

**The Crabs** — *drive: breed.* Giant evolved crabs; a silly-but-earnest tyranid analogue. Take over water worlds and repopulate; **convert worlds to water worlds** — a staged, nearly irreversible process; reversing needs a conversion-undo device (delivery contracts). Don't get politically involved, but fight anyone in their way. Water worlds have particular resource types of varying use to other factions. *Regime if dominant:* a galaxy of water worlds. [DECIDED]

**The Cyborg Cult** — *drive: convert and absorb.* Best tech in the galaxy. Know they're disliked; not purely aggressive; use trickery. **Kill and repurpose crew.** Can be reasoned with when weak. Pacts with Cromdar (bodies for the war ↔ bigger harvest). *Regime if dominant:* quietly homogenised, high-tech galaxy. [DECIDED]

### 7.3 Wildcards

**Scientists' Coalition** — *chaotic neutral; explore the fringes of science.* Form and break relationships quickly. Others are wary but know there's a lot to gain. Source of anomalies, tech leaks, experiments. **Their experiments produce the Furreedom Fighters** (more experiments → more fighters). [DECIDED]

**Furreedom Fighters** — mutated animal-human hybrids; cast-offs of scientists' experiments who formed their own society. **Suicidally opposed to the Scientists.** No real hope of domination, and they know it. Useful tools for factions who oppose the Scientists. [DECIDED]

**The Transcended** — sentient goo that "saw into the heavens". Effectively neutral; reach out only when necessary. Spiritually driven but hold **WMD-class** capability and would rather destroy themselves than let someone else do it. Function as a deterrent: rarely triggered, galaxy-altering if pushed. [DECIDED]

**Isolationist worlds** — *not a faction*: individual planets that closed themselves off. Fortress worlds packed with armaments, **holding strategically significant locations (chokepoints)**. Occasionally reach out for supplies, then close again. Offer a unique opportunity to gain something very cool. Likely the last holdouts in any total-domination scenario → natural brake on runaway wins. [DECIDED]

### 7.4 Neutral pool

**Independent worlds** — neutral ground and the main source of contracts. A no-man's land that gets fought over. A dominant faction of bad disposition will eventually absorb them; a benign one integrates them softly. Factions can push past them. [DECIDED]

## 7b. Faction simulation framework [DECIDED unless tagged]

### Fleets & the observer rule
- A faction's military is **abstract named fleets**: strength, composition, supplies, location on the lane graph. They materialise as real ships only when they enter the player's bubble.
- **No observer effect (hard requirement):** abstract and full-fidelity resolution must give statistically equivalent outcomes; event rates are identical in and out of the bubble; materialising/dematerialising conserves state (damage, supplies, composition) with no re-rolls.
- Abstract engagements run as **continuous attrition over time**, not instant results, so a fleet can materialise mid-battle with consistent state. **Parity tests** run the same engagements in both modes and compare outcome distributions (a build requirement).
- **Many-ship battles are pairings of Stage 3 duels** [DECIDED, Draft 52]: each ship engages one target at a time and every pair is an ordinary duel (abstract or full fidelity); a ship whose duel ends picks a new target. Parity follows from the duel parity tests plus a test of target selection; full-fidelity many-ship fights (Stage 14) use the same pairing.

### Decision-making
All factions choose from the **same action set** (expand, build, trade, raid, declare war, form a pact, reinforce, …), scored by drives and temperament, modified by leader and desperation. Unique mechanics (Crab conversion, Collector impunity, Cult infiltration, etc.) are extra actions on top.

### Territory
Worlds hold a per-faction **influence** value (not binary ownership). Influence moves with fleets, trade, diplomacy, subversion and conversion; control comes from passing a threshold. This models no-man's land, slow absorption of independents, and fortress holdouts naturally.

### War
Fleets fight at nodes; outcomes depend on strength, **supply** (physical lines through lanes, so blockades matter) and chokepoints. Ground invasions are abstracted into arms consumed plus orbital control.

### Fates
- Factions can be **defeated**: give up and join another faction, collapse into remnants, or be destroyed. The Transcended and Isolationist worlds can't be absorbed. **Splintering is on the later pile.**
- **Piracy is an idea, not (only) a faction.** A sufficiently crushed faction may turn to it; remnants become **pirate cells that remember who they were** (origin faction, grudges, affinities). Some pirates are innate. Each faction has a **piracy inclination**. [PROPOSED values] **High:** Cromdar, Furreedom, Collectors (go underground as raiders/slavers). **Medium:** Merchants (breaks into smuggler trading houses). **Low:** Federation (deserters only), Scientists, Cult (hidden sleeper cells rather than raiders). **None:** Crabs (survive as dormant eggs and return later), Transcended, Isolationists.
- Pirates, Collectors, Crabs and the Cult are deliberately hard to eliminate so the sim doesn't empty out.
- **As built (Stage 8e-2, Draft 67; numbers PROPOSED, in `data/factions/`):** a faction that holds no world for **90 days** is beaten: its wars, pacts and coalition end and its influence is gone. By its **piracy** entry it either **turns pirate** (Cromdar always, as two raider clans; the Merchants half the time, as one smuggler clan), its last ships and money shared between the clans, or **joins the living faction it likes best** with its ships (up to that faction's fleet limit; the rest are paid off), its money and what it knows; the Federation always does, with one ship in four deserting as a privateer clan. A faction nobody living is on good terms with turns pirate. Remnant clans remember their faction and the one it hated most. **A return:** ten years or more after the fall, a remnant clan with 8 ships and 10,000 credits, whose haven no one rules, brings its faction back on the free worlds of the haven's system, with its old name and grudges and a new leader; its other clans rejoin it. Fates and returns count as churn. `--lever fall=<faction>` tests them. **How often** [DECIDED, Draft 68]: without a player no faction fell in 300 seeds of 100 years. Falls should come mostly from the player tipping the scales; simulate player crews (the Stage 9 bot) making decisions, and only if that does not bring more falls, loosen the trigger a little. Keep an eye on it each sweep.

### As built: factions core (Stage 8b) [DECIDED, Draft 55]
Numbers live in `data/factions/tuning.toml`; each faction's drives, principle, affinity and leader archetypes in `data/factions/factions.toml`. Money is credits (Scrip and Marks come later).
- **Influence** (Territory above): every world holds each faction's influence, 0–1000, together never above 1000 (the rest is the world's independence). A faction **takes control at 600** and **keeps it while at 500** and no one else reaches 600, so worlds do not flip on small changes. Home regions start at 800. Influence fades 10 a week on worlds a faction does not hold and settles toward 800 on worlds it does. Influence is public: sightings record it, so factions judge rivals' holds from news, with delay.
- **Treasury:** a daily **levy per person scaled by welfare** (how well the world's needs are met) on controlled worlds, against **upkeep that grows with distance from the faction's hub** (overextension: a compact heartland pays, far-flung worlds cost). A faction that cannot pay suffers **unrest**: its costliest far world (never one in its hub system) loses 100 influence a week, so an overstretched realm sheds worlds one at a time.
- **Decisions** (`sim-ai`, beliefs only) once a game week, staggered by faction, up to two actions each: **expand** into a sighted world within 120 h whose believed levy beats its upkeep; **consolidate** a held world under pressure (governors report rival influence on worlds it holds); **propose** or **break** a pact. Each action is scored by its drive (with the leader's tilt) times what it is worth, with a little noise; a faction keeps half its desperation reserve unless reckless. Pushing into a world another faction controls achieves half the gain, and a fifth in that faction's **home region**: borders shift, heartlands hold (taking them is war, 8c).
- **Leaders:** drawn per seed from the faction's archetypes; tilt its drives while they rule; **strength** scales what each action achieves (50–150%). Death by age (12–30 years) brings the strongest of three candidates, or any of them when the faction is desperate.
- **Pacts** (non-aggression plus sharing): two-sided (the other side decides on its own view); partners do not contest worlds the other holds or leads in, and share all their beliefs weekly. A pact lasts 5–12 years and is renewed if both still want it, else it lapses. A faction **breaks** a pact when what it forbids is worth more than the pact plus its principle; the wronged side's grudge grows with each betrayal (60, 120, 180, up to 200, fading a point a week). Nobody offers or accepts a pact it would break at once.
- **Desperation** (0–100): treasury under 60 days of upkeep, or fewer worlds than its peak. It lowers the bar for breaking pacts, raises the wish for allies, and lets a weak candidate succeed.
- **Chronicle headlines:** worlds changing hands, pacts signed, lapsed or broken, leaders succeeding (renewals are counted, not headlines).
- **Sweep criteria (8b):** every faction still holds a world after 50 years, none holds more than 60% of worlds, at least 5% stay independent, and at least one pact is signed. Result: 100/100 seeds; the largest faction holds 22–37% of worlds, 24–53% stay independent, 31–97 changes of hands and up to 10 pacts per seed in 50 years.
- **Administration** (Stage 8d3, Draft 64; number PROPOSED): a realm of more than 50 million people spends a share of what its levy leaves after upkeep on running itself, equal to the share of its people above that allowance (100M people: half the surplus; 200M: three quarters). Small realms pay nothing, and it never costs more than the surplus, so it cannot cause unrest. Before it, levies grew with population (about 2.7× in a century) while upkeep did not, the richest faction spent only 17% of its surplus, and it ended 100 years with 105M credits in the median seed.

### As built: fleets, war and pirates (Stage 8c) [DECIDED, Draft 56]
Numbers live in `data/fleets/fleets.toml` (classes, fleets, pirates) and the `[war]` table of `data/factions/tuning.toml`; each faction's `navy` and `aggression` in `data/factions/factions.toml`.
- **Warships:** three placeholder classes (corvette, frigate, cruiser), each a full ship from a crew scenario, with build goods, build days, speed, daily supply and a strength. Every fleet ship is a real `Ship` (one state, two steppers), so battles are fought ship by ship.
- **Building:** a faction builds at its shipyard (its most populous world in its hub system) when it wants more strength than it has: `held worlds × navy / 100`, plus half again its believed threat. The yard buys the goods from that market's surplus, only from treasury above the reserve, and never while one of its fleets is hungry. What the yard still needs is **on order** at its world: it counts towards the stock the world wants, so the price there rises and traders bring the goods; the yard buys only stock above the world's own needs (war demand shows in prices). Fleets: at most 4 per faction, 6 ships each.
- **Supply:** fleets carry 30 days of food, fuel and (at war only) munitions, resupplying at a world their owner holds within 72 h along lanes no enemy fleet sits on (blockades). A fleet out of supply loses a ship every 14 days and heads home to resupply; a supplied fleet repairs 10% a day.
- **War** (`sim-ai`, beliefs only): a faction declares war on one it feels badly enough about for its aggression (Federation 10, Merchants 25, Cromdar 80), with no pact or truce, when it believes its fleets at least 150% of the enemy forces it knows of and it holds worlds within reach of the enemy's. Fleets go first to their own systems where enemy fleets sit (governors report them), then the strongest attacks the most populous enemy world within supply reach (the next one too, with three or more fleets), the rest hold the frontier. A war **ends on its goals**: a side offers peace, and accepts it, when it is outmatched, has nothing left within reach to take, or its weariness (a day at war adds 1, a lost ship 30) passes 365; then a three-year truce.
- **Battles:** fleets of factions at war in one system fight rounds of paired abstract duels (Draft 52); a stalemate sends the weaker side home.
- **Occupation:** a fleet holding orbit over enemy worlds with no enemy fleet there takes 40 influence a day from the ruler of each (10% of that in the ruler's home region) using 5 munitions a day; the ruler loses what the occupier gains, so worlds change hands in war.
- **Pirates (basics; clans, tolls and hunting in 8e, below):** three innate cells, each with a haven on an independent world in a system no faction holds a world in. A cell lies in wait for a week at a time in a system within 60 h of its haven (picked at random from public geography) and raids trade ships leaving it (10% each, taking half of every lot). The loot goes on the haven's market; the cell is paid half its value there, pays 150 a ship a day, buys a ship when it has twice a corvette's price to spare (up to 6) and loses one every 14 days it cannot pay; a cell with no ships is gone, and a new one forms every three years while fewer than three remain. A raided trade ship steers clear of that system for 90 days (its own belief; the player is raided on the same rules). Pirate ships are counted, not stepped, until something fights them.
- **Headlines:** wars declared, peace made, battles, pirate cells forming and falling.
- **Raid notice (player-facing; approved mock-up):** a raided trader keeps a note of its last raid (when, leaving where, what was taken, what it had paid). The trade screens show the player's as a banner under the top bar until dismissed or replaced, with the `raided` sound cue and a line in the docked system's traffic list; the trade map rings each system the player remembers pirates at, with "pirates · raided you N d ago" and a line on its system card, for the 90 days the ship remembers.
- **Sweep criteria (8c):** a major may fall (hold no worlds) in at most 15% of seeds (defeat is allowed; fates are 8e-2), replacing 8b's every-faction-survives rule; pirates must survive (a cell at the end) and must not take over trade (at most 5 raids per trade ship a year). Result over 100 seeds × 50 years: 100/100 pass; 86% of seeds see war (median 6 wars, 15 battles in a war seed; the longest about a year); war goods at the shipyards cost 122% of their peace price at the median; majors fell in 6% of seeds; pirates raid 0.2–3.8 times per trade ship a year (median 1.7), with 1–3 cells alive at the end.
- **Not yet:** a raid is a roll, not a fight, for every trader. In Stage 14 a raid becomes a fight for everyone (an abstract duel for NPC traders, the bubble for the player, who can then fight back), as the no-observer-effect rule requires; Cromdar's succession by challenge; the 8b home-region shedding balance (8d).

### As built: hegemony, coalitions, Federation and Cromdar (Stage 8d) [DECIDED, Draft 59]
Numbers live in the `[hegemony]`, `[coalitions]`, `[provocation]`, `[conquest]` and `[challenge]` tables of `data/factions/tuning.toml`; each faction's traits in `data/factions/factions.toml`.
- **Hegemony score** (§8.1): each faction's weighted share of the galaxy's people on held worlds (30), fleet strength (30), levy (25) and chokepoints (15), independent worlds counted in the totals. A faction becomes **the hegemon** after a year at 65% or more, and stays one until below 60%. Each faction judges the others' scores from its beliefs; the true score feeds the chronicle and the sweep.
- **Coalitions:** willingness rises 5 a point of believed score above 50%, plus 30 when the power holds worlds within reach, plus half its dislike and a quarter of its desperation; a faction joins at 100 (never against a pact partner). Members do not contest each other's worlds, share beliefs, answer each other's wars on the power (a call to arms) and need no hatred to go to war on it, counting their allies' forces with their own. A member stays at least 2 years and leaves once the believed score falls below 45%; no rejoining for a year.
- **Internal strife, secession and favours** (favours: Draft 63): see §8.1. Over 100 seeds × 100 years favours lengthen the median seed's longest hegemony from 2.4 to 5.6 years (longest of all 8.1; limit 40). Headlines: a faction paying to hold its far worlds, and when it no longer can.
- **Traits** (generic; any faction may carry any of them, so no faction is special-cased in code):
  - **Restraint and deterrence** (the Federation): provocation toward a faction builds from each of its ships that faction sinks (15), each world it takes (40), a war declared on it (120) or on a pact partner (60), fading 2 a week. It declares war only on a faction whose provocation reached 100 (in place of the hatred test), and when a war starts it **mobilises** for 30–60 days (drawn) before its fleets move. Everyone believes its forces 150% of what they have sighted (its reserve, known by reputation).
  - **War need** (Cromdar): need (0–100) grows 30 a year of peace; each day at war wears 3 days of peace off it. It feeds desperation, and at 60 or more Cromdar goes to war on any rival it can beat without needing hatred. Its targets weigh **plunder** (people on prize worlds, scaled by its share of both sides' strength) heavily and hatred lightly.
  - **Manpower** (Cromdar): it lays down its cheapest class, its yards need 70% of the build goods, and its fleets take 2 extra ships.
  - **Succession by challenge** (Cromdar): a leader who loses a war (makes peace having lost more worlds to the enemy than taken) or leads a year-long weak spell (real hardship, money or worlds; war need alone is not weakness) is overthrown by the fiercest of three candidates (most expand tilt less pact tilt). Tilts stay inside the archetypes' bounds, so challenges never ratchet a faction to extremes. A new leader is safe for 5 years.
- **Occupation costs** (every conqueror): a world taken in war is stripped of 30% of its market stock (the conqueror is paid its value) and resists for 3 years, the conqueror's influence there falling 15 a week, so a conquest held thinly slips back to independence.
- **Headlines:** hegemonies beginning and ending, coalitions joined and left, leaders overthrown.
- **Dev test lever:** `sweep --lever hegemon=<faction>` (and `chronicle --lever`) hands one faction 60% of the worlds, 20M credits and a full navy, so criterion 3 is also checked where hegemony is forced. Not part of the seed.
- **Sweep criteria (8d):** criterion 3 (hegemonies judged at 40 years, at least 80% ended in time) and criterion 4 (**churn**: each seed's wars declared, pacts broken and coalitions joined average **0.5–6 a decade** in at least 80% of seeds, the rest allowed as weird seeds; agreed 2026-11-28 from a measured median of 1.5 and 95th percentile of 4.3), on natural and levered seeds; the lever must make a hegemon in at least 80% of seeds. Churn is thin with three factions (12 of 100 seeds saw no war in 100 years); the band is revisited as the other factions arrive (Stages 10–12). Results over 100 seeds × 100 years are in `docs/changelog.md`.
- **Not yet:** Federation credit confidence, War Scrip and the Merchants-Cromdar investment loop wait for currencies; embargoes and market closures by coalitions come later; hoards are handled by administration costs (Draft 64, above).

### Pirates (mechanics) [DECIDED]
- **Entry:** fleets cut off from supply, lost hubs, or an extremely dwindled faction with high piracy inclination turn raider. Cells **remember their origin** (grudges, affinities).
- **Exit:** a cell can **rejoin** the origin faction if it recovers, be hired, or — if the pirate faction does well enough — **rebuild into a legitimate faction**.
- **Structure:** a **cell** is a few fleets plus a haven; cells merge into **clans** by absorbing others. About **3 innate clans** at start with different temperaments: grab-everything raiders, privateers for hire, smuggler-fences who avoid fights. Clans fight on contact; winners absorb losers.
- **Economy:** pirates obey the same rules as everyone: they need **prey (traffic)**, a **haven/fence** to sell loot, and supply. Too many pirates starve their own prey; cutting havens cripples them — a natural balancing loop and a target for factions and the player.
- **Tolls:** pirates may offer **pay-and-pass protection** to traders and the player (a middle state between raiding and trading; a line of convenience). [Draft 62]
  - A demand **pauses the game**, because flying on past counts as refusing.
  - **Refusing leads to ship-to-ship combat.**
  - **Paying does not improve your standing with the pirates; refusing hurts it.** Once it is bad enough they stop demanding and simply attack.
  - NPC traders face the same choice and consequences (pillar 6).
  - Standing is held **per clan**. It is repeated refusals that really hurt it, and the grudge **fades slowly** over time.
  - **A toll is usually not much money**, so paying is the normal choice; refusing risks the ship and cargo.
  - **Until later stages (Stage 8e):** a refusal is resolved with the raid roll, and standing is a per-clan count of refusals. Stage 9 reputation replaces the count; combat and its penalties come later (Stage 14).
  - The roll after a refusal is far likelier than the 10% ambush chance, and the toll is set from the cargo's value so that paying is clearly cheaper than the expected loss. Numbers are data.
- **Physical pirates (Draft 70) [DECIDED; numbers PROPOSED; built in Stage 9, see "As built (Stage 9 part 1)" below].** Replaces the encounter rules of Stage 8e-1:
  - **Where:** a clan splits into packs of named ships. Each pack sits on one lane out of a system and only catches ships that use that lane, entering or leaving it. Clans and packs fly to a new place along the lanes. Never between planets of one system.
  - **Catching:** a pack stops one ship at a time and is then busy (about 12 hours). The chance depends on pack size, how full the hold is and patrols nearby, not a flat 10%.
  - **Knowing:** news only. Crews that were stopped report it at hubs; reports have an age and go stale.
  - **The stop:** temperament still decides whether they ask first. A toll can be paid in cargo, or refused. Paying buys 3 days without trouble from that clan. One refusal is forgotten every 180 days.
  - **Escape:** when attacked, asked first or not, the game pauses: run, dump cargo and run, or surrender (half of each lot). The odds come from the number of pirates, how full the hold is and how much is dumped, about 40% in a typical case. A failed escape costs more (about three quarters). Running counts as a refusal only if they asked for a toll first. AI crews choose by the same rules. Fighting joins in Stage 14; engines and crew skill in Stages 13a to 14.
  - **Losses:** a failed escape sometimes destroys the ship (about 1 in 10), the player's too, who respawns as in §10b. A lost AI crew is replaced at a hub after about 90 days. Paying and surrendering are always safe.
  - **Survival:** clans choose lanes from takings and traffic they have seen, not at random; if that is not enough, upkeep comes down until about 3 clans live. Measured before this (24 seeds, 100 years): 0.9 clans alive on average, a median life of 324 days, 69 years in 100 with any clan.
- **As built (Stage 9 part 1, Draft 71; numbers PROPOSED, in `data/fleets/fleets.toml` `[pirates.packs]` and `[pirates.escape]`):**
  - **Packs:** a clan works one system at a time and flies there along the lanes, hunting only once it arrives. Its ships split into packs of up to 3, one to a lane out of that system, busiest lanes first by the traffic it has counted there. A pack stops ships setting out along its lane or arriving down it (before they dock or pass on), one at a time, and is then busy for 12 hours. Ships are not named yet (nothing shows them until the player screens).
  - **Catching:** 5% a pack ship for a full hold, at most 25%; half that for a nearly empty hold; 30% of it with a faction fleet in the system. An empty hold is never stopped.
  - **The stop:** temperaments and tolls as in 8e-1 (10% of the cargo's value, in credits, or in cargo from a ship that cannot pay). Paying buys 3 days without trouble from that clan. Crews choose by the least expected loss, counting their ship and lives as 20,000 credits: asked, they nearly always pay; attacked, they surrender (half of each lot) or run. Escape odds: 70%, less 5 a pirate after the first, less 25 for a full hold, plus 40 for a hold dumped whole (dumping and running drops half of each lot, which the pirates scoop up); 40% for two pirates and a full hold. A failed escape loses three quarters of each lot and destroys the ship 1 time in 10. Running after a demand is a refusal; surrendering is not.
  - **The player (owner's choice, 2026-12-05):** the toll still waits for the player's answer on the toll card. Refusing, or being attacked, the player's crew answers by the same rule as every crew until the player screens are designed (Stage 13b); the card's odds on refusing are that rule's answer. The pause for the escape choice comes with those screens.
  - **Losses:** a lost trader keeps its slot. After 90 days a new crew (starting credits, knowing only its port) starts in it at a faction hub its faction still holds, picked at random. The player wakes at once at the nearest such hub with their credits, charts and memory in a new ship (no insurance or standing yet, §10b); with no hub held, where the ship was lost.
  - **News:** crews attacked report the system at the next faction hub they dock at, as before; crews docking at a hub hear the reports there under 90 days old and steer clear of those systems until they go stale. A paid toll is not news (reporting it emptied busy routes and starved worlds).
  - **Survival:** a clan moving on writes down what its stay paid a day (its last 12 stays) and goes back to the best of them, trying new ground a quarter of the time. It buys a ship only while its takings there would pay the bigger clan's upkeep twice over, so it grows only as far as its prey carries it. Upkeep is 65 credits a ship a day (was 150). Over 100 seeds × 100 years (all pass): 2.3 clans alive on an average day (median seed; was 0.9), 0.2 raids a trade ship-year, 4 trade ships lost a seed (most 26), the hungriest world 216 per mille of days (limit 250), and trade never below 39% of its peak (floor 30%; was 47%).
  - **Commanded departures** are seen by pirates: an order given between hours used to skip the stop.
- **As built (Stage 8e-1, Draft 66; numbers PROPOSED, in `data/fleets/fleets.toml`; encounters and the raid roll superseded by Stage 9 part 1 above):**
  - **Encounters:** a loaded ship leaving a system where a clan lies in wait is stopped 10% of the time. The clan's temperament decides: **raiders** demand a toll a quarter of the time and otherwise attack; **privateers** and **smugglers** always ask first. Temperaments, names and a grudge against one major go round in turn, so the first three clans differ. A clan leans towards the home region it hates, and stays on where its takings cover its upkeep twice over.
  - **Tolls:** 10% of the cargo's value at base prices, or that share of the cargo from a ship that cannot pay (which counts as paying). Refusing, or being attacked without a demand, means a raid 60% of the time for half the cargo. From 3 refusals a clan attacks that ship on sight; one refusal is forgotten every 180 days. NPC traders pay when the toll is no more than refusing costs on average. The player's demand pauses the game and waits; flying on without an answer is a refusal.
  - **Ships:** pirate ships are real ships (up to 24 in a clan), and every pirate fight is paired duels, as in a faction battle. **Clans that meet fight**, and the winner takes in the loser's ships and money; smugglers slip away instead.
  - **Hunting:** ships report at faction hubs where they were raided. A faction at peace with no world invaded sends its strongest fleet to the nearest haven it knows of, else to where three or more raids were reported in 90 days, within supply reach. A clan outmatched by a fleet usually slips home (25% are caught first and fight one round); one that loses ships gives its haven away. A haven that is found is **sacked**: half the ships cover the rest's escape, and the clan loses its money and settles elsewhere. A fleet at a haven its faction believes in, where no clan lives any more (it died, was absorbed or moved), forgets it (Draft 77): before, only sacking cleared the belief, and in seed 50 Cromdar's fleet guarded a dead haven for years while a clan blockaded the Federation's hub for 31 years (the Federation's yard there never got its build goods, so it had no fleet).
- **Targets:** ships first; appetite for stronger targets (convoys, escorted fleets) grows with size. Outposts and independent worlds only once large (as havens). Not core faction worlds.

### Information & beliefs [DECIDED]
- Information is **hidden and guessed at**. Every faction decides from its **beliefs**, not ground truth: strength estimates carry age and uncertainty.
- Information moves along **physical routes** (ships, couriers, lane travel) and can be **stale before it reaches a hub** for wider distribution.
- **Maps:** exploration reveals things to the *faction*, which can share it: automatically under pacts/alliances, otherwise as a tradeable **charts** good. How much each faction knows at the start is set in step 5 (information model).

### Federation of Sol (mechanics) [DECIDED]
- **Restraint:** a provocation score builds from attacks on Federation ships, worlds and allies; offensive action needs a threshold plus **mobilisation delay** — slow, but heavy.
- **Deterrence:** its reserve fleet counts in other factions' decisions. Because others act on *beliefs* that lag reality, a weakening Federation is dangerous before anyone sees it; when it cracks, everyone recalculates at once (opportunistic attacks, credit-confidence crash, worlds go independent, patrols vanish, pirate surge). No scripted event.
- **Diplomacy:** two-sided and consensual. Factions **may break deals**; weakened factions get betrayed more often. Breaking a deal is a tagged deed: principled factions rarely break deals, mercenary ones do when gain exceeds cost. This gives pact-level **churn** while macro equilibrium holds. **Exception to same-rules:** NPC factions break deals with the *player* only in response to the player's actions.
- **Exploration:** it explores and shares what it finds.
- **Credit confidence:** falls with Federation losses, war and instability; drives prices, tariffs and swings in Marks/Scrip exchange rates. The player's wealth is exposed (hedge with goods or other currencies).
- **Law:** sets the contraband list in its space and runs customs; scan frequency depends on standing, notoriety and system security. Safe but strict.

### Merchants of the Glacier (mechanics) [DECIDED]
- **Expansion by dependence:** trade ties, debt and market share, not fleets; little navy, hired security.
- **They trade with everyone,** and try to supply **both sides** of any conflict, prolonging wars unless blockaded. Under the same reputation rules this is a tagged deed (mercenary), costing standing with principled factions, which the Merchants accept.
- **Monopoly:** market share per good per region gives pricing power and Marks leverage; backlash feeds coalitions under the same hegemony rules.
- **Fur vs. the Furreedom:** built-in friction, played earnestly.
- **Growth compulsion:** stalled growth pushes them toward riskier moves (debt, aggressive expansion).
- **As built (Stage 8e-3, Draft 67; numbers PROPOSED, in `data/factions/factions.toml`):** two traits any faction may carry. **Supplier:** while it is at peace and others are at war, it hires real trade ships docked at its hub (two at a time for each side, the side with fewest first) to carry war goods from where it believes there is surplus to the yard it last saw wanting them. The ship flies its own lanes and can be raided or stopped for a toll; at a yard an enemy fleet sits over, it waits. A hire lasts 120 days at most and ends with the war. The supplier takes 80% of the profit. **Growth:** after 730 days without gaining a world, its expand drive rises by 20 and it values every pact 10 more, until it gains one. Debt waits for currencies; the standing cost of supplying both sides waits for Stage 9.
- **Environmental hardening** (ships weather any climate) is **theming only**: no access gating.

### Cromdar (mechanics) [DECIDED unless tagged]
- **War need:** a **war-dependence** value. The economy is geared to arms, so prolonged peace erodes stability and pushes Cromdar to find a war. Targets are chosen by **plunder value and weakness**, lightly weighted by ideological hatred; war must be a profitable calculation, not a suicidal reflex.
- **War Scrip:** inflated by wartime printing, collapses with defeat, trusted mainly in Cromdar space and black markets.
- **Manpower:** population converts into fleet strength; it can sustain attrition others can't (bigger, cheaper, lower-quality fleets). Quantity over quality.
- **Occupation has real costs:** conquered worlds are stripped for goods and produce unrest → resistance → eventually pirate or independent cells.
- **Succession by challenge:** leaders who lose wars or look weak are replaced, usually by someone fiercer. This is **flavour** (everything to Cromdar is war and strength); **leader tilt stays clamped or rotated** so it doesn't ratchet to extremes. [DECIDED]
- **Merchants and the war** [DECIDED; mechanism PROPOSED]: Merchants invest harder in a war Cromdar looks like winning (credit, supply — speeding victory) and **sell off when it looks shaky** (calling debts, dumping Scrip), which can hasten defeat. They act on *beliefs* about the war, not truth, so **news is a lever** (a carried defeat report can trigger a sell-off). Cromdar knows this and acts accordingly. The feedback loop must be **bounded** so cascades are occasional, not constant.
- **Cromdar's responses** [PROPOSED]: suppress or intercept bad news, court/bribe Merchants, launch showy offensives to look strong, embargo or seize Merchant assets in desperation.

### Cyborg Cult (mechanics) [DECIDED unless tagged]
- **Hidden influence:** expands by trickery; influence on worlds is **hidden until it crosses a threshold**. Others only see it through beliefs and intel; the Federation and Scientists act as counter-intelligence.
- **Parasitic pacts:** a long pact raises the Cult's hidden influence inside its partner (a deal with Cromdar quietly turns Cromdar into a host).
- **Kill and repurpose:** boardings convert crews into cyborg units.
- **Tech:** the best in the galaxy; available through **sale and mission rewards, only at high standing**.
- **Temperament:** reasonable and negotiable when weak; **drops the mask** and becomes predatory when strong.
- **Stealth dominance** is a real path: others only form a coalition once the influence becomes visible. Identifying it needs **tells** [PROPOSED]: unexplained disappearances, converging trade patterns, oddly behaving crews, tech drift, plus scans and intel assets.

### Collectors (mechanics) [DECIDED unless tagged]
- **Sneaky actors, not subverters.** Each possible abduction is scored on **detection chance × consequence** (surviving witnesses, patrol density, the target's backing). They abduct from ships and from worlds; quiet disappearances leave tells similar to the Cult's, but the Collectors aren't trying to take over.
- **Completionists:** a catalogue, not a mass harvest. They want one of each rare thing and prize rare fauna and unusual people. Premium buyers for fauna-capture contracts; the Transcended are a dangerous temptation.
- **Trade:** rare lifeforms, information, rare goods. They may use an **important person as leverage** (hostage).
- **Captured crew** are kept alive at a collection site. Rescue is always possible but gets harder with time; eventually they are catalogued.
- **The captain can be captured** — close to a lose condition. Consequences are in §10 (jailbreak → crew rescue on a timer → restart).

### Crabs (mechanics) [DECIDED unless tagged]
- **Growth is dictated by their ability to conquer** water worlds; brood strength scales with worlds held. [DECIDED dampers: conversion consumes brood and needs a staging force; overextension thins defences; coalitions under the normal hegemony rules.]
- **Conversion stages:** seeding → flooding → brood → established. Early reversal is cheap; late reversal is nearly impossible. The **reversal device** (bio-tech + machinery) displaces the colony, so the Crabs fight to defend.
- **Boarders:** organic ships; their boarding raids send **crab swarms** into your ship in the top-down mode (earnest-silly encounter type).
- **Pests:** no pacts, no diplomacy, no negotiation. Everyone has to deal with them; they fight anyone in their way. [PROPOSED] Pest pressure acts as a drag on every faction's resources; contracts include pest control, reversal-device deliveries and nest surveys; water-world resources (aquatic harvest etc.) become available when worlds are cleared or reversed.

### Scientists' Coalition (mechanics) [DECIDED]
- **No territory:** a network of labs and research stations hosted on other factions' worlds by agreement, plus a few fringe sites. Influence is research access, not land: embedded and vulnerable.
- **Accidents:** experiments sometimes go wrong (anomaly zones, escaped fauna, contamination on worlds), with the rate tied to experiment intensity. These are sim events that become hazards and contracts, and they **feed the Furreedom**.
- **Breakthroughs:** they leak or sell tech breakthroughs to whoever interests them most, giving an unpredictable edge. Bounded so no single breakthrough decides a run.
- **Volatile deals:** they form and break pacts quickly. Others expect it, so a breach costs them less reputation; their pacts are cheap, short and low-value. A **deliberate exception** to the usual deal-breaking cost.

### Furreedom Fighters (mechanics) [DECIDED]
- **Where they live:** a small refuge world or station plus hidden enclaves (fringe worlds, derelicts, independent worlds). Hard to hunt.
- **Fighting:** risk tolerance toward the Scientists is effectively unlimited — they hit labs at terrible odds, and their attacks can trigger accidents and releases. Cautious toward everyone else.
- **Patrons:** factions opposed to the Scientists can arm and shelter them as proxies. The Furreedom don't care how they're used as long as it harms the Scientists (no trust or resentment mechanic); spillover and alignment costs still fall on the patron.
- **Origin:** more experiments produce more refugees and fighters; Scientist extermination thins them.
- **If the Scientists are destroyed,** they turn to **piracy**. If they ever grow big enough they try to take over, which should be **extremely unlikely**.

### The Transcended (mechanics) [DECIDED unless tagged]
- **Tolerant of harassment**; too much pushes them over the edge. They trigger the weapon when they feel **sufficiently threatened and see total collapse as the inevitable outcome**. Self-destruction is preferred to capture.
- **System-scale devastation:** the system becomes a permanent dead zone (economy gone, lanes unsafe, anomalies). Regional catastrophe, not galaxy-wide.
- **Capability is opaque:** other factions only hold beliefs about it, so a reckless faction (e.g., Cromdar) might misjudge and attack.
- **Contact is rare:** they only reach out when absolutely necessary, for delicate contract work or something they can't do themselves, paid in knowledge or unique rewards, and only at high standing.
- [PROPOSED] Their trigger runs on *their own* beliefs about their prospects and is **skeptical**: it needs sustained evidence, so a single report (even a stale or misleading one) can't bait them.

### Isolationist worlds (mechanics) [DECIDED unless tagged]
- **About 6–8 worlds** out of roughly 200, at chokepoints. Each gets a **generated archetype** (paranoid, religious, post-plague, faction exiles) and **one unique reward** from a hand-authored set of ~10, so each is memorable.
- **Reaching out:** when supplies run low they open a **trading window** as an event. Factions and traders race to deal with them; it's a chance for the player to earn access.
- **Two routes to the reward:** a dominant faction can **besiege and crack** them at heavy cost (the conqueror takes the prize), or the player can **earn trust at high standing** — extremely hard. [PROPOSED reading of "the planet cracked before we did"] Sieges are **endurance races**: besiegers' supply and morale against the fortress's internal cohesion and supplies. Blockades, sabotage and demoralising news are levers.
- **Lanes:** their guns cover only their own system; traffic can pass. Any faction that wants secure routes must eventually reduce them. Under total domination, they are the **last holdouts**.

### Leaders
- Every faction has **leaders**: named, slightly shift the faction's values in a direction, exist and are killable but usually **heavily fortified**.
- A **weak nation may collapse with its leader**; a strong one has a **succession plan**. [DECIDED] On **death by age, succession always happens**; a **desperate faction might not choose the strongest leader.**
- Leader change can lift a blacklist (§5c). Assassination contracts, if included, are rare and hard, with spillover/alignment costs. [PROPOSED]

## 8. Dominance, balance, relationships

### 8.1 Hegemony and coalitions [DECIDED, mechanics PROPOSED]
- It is *possible* for one faction to rule the galaxy; dominance has large, visible effects (§7 regimes).
- Each faction has a **hegemony score** (size, economy, military). Other factions' willingness to form coalitions **rises with it**. The sim therefore drifts back toward balance.
- Holding dominance takes **upkeep** (favours, deliveries, sabotage of rivals, suppressing coalitions).
- Guard against **thrashing** (coalitions forming/dissolving every few ticks) via stickiness, and against **permanent oscillation** via headless testing.
- Dominant factions need a **slow decay** (overextension, internal strife) so a run never ends in stasis.
- **Internal strife** [DECIDED, Draft 58; numbers PROPOSED]: strife acts on **territory, not the treasury**. From the day a faction becomes the hegemon, each week every world it holds outside its home region and hub system loses influence: a little for each point of score above the hegemony's end line, plus a little for each full year since strife began. Strife **outlasts the hegemony** and ends only once the faction's score falls well below the end line, so a fallen hegemon declines for real instead of dipping under the line and re-forming a year later. A world strife breaks away **secedes**: the faction's influence there goes to zero and it does not expand into it again for about ten years, so losses stick instead of being retaken the next week. Heartlands hold. (Strife as extra upkeep, Stage 8d's first try, never bit: a hegemon's levy was about twice its upkeep and it banked the rest.)
- **Favours** [DECIDED, Draft 63; numbers PROPOSED]: a faction in strife spends credits to slow it. Each week it may keep up to 60% of the influence strife would take from each far world, at 80 credits a point (the consolidating rate), **doubling with each full year of strife**: money buys time, never permanence (the share kept stays under 100%). It spends at most 5% of its treasury above its reserve a week, scaled by its own `favours` (Merchants 100, Federation 60, Cromdar 30), on the worlds nearest to breaking away first, then the most populous. The decision uses the faction's own records and beliefs; the credits leave the game. Hoards outside strife are held down by administration costs (Draft 64, §7b).
- **Hegemony score** [PROPOSED structure]: weighted share of economy, fleet strength, influence over worlds, chokepoints held, and currency strength.
- **Coalition willingness** rises with hegemony, threat proximity, affinity and desperation, with stickiness. Coalitions coordinate war, embargoes, shared intel and market closures, and dissolve when the threat falls. [PROPOSED]
- **Membership:** Crabs, Transcended and Isolationists never join coalitions (Crabs are handled as pests). **Furreedom are proxies until they're large enough, then they can join coalitions** [DECIDED]. Coalitions are visible to the player as named events. [PROPOSED]
- **Independent worlds** [PROPOSED]: some agency — they can petition a faction for protection and choose a patron by influence, safety and prices, not only be absorbed by force.

### 8.2 Two relationship layers [DECIDED]
1. **Affinity** — thematic, stable (Federation likes diplomacy, distrusts the Cult, etc.).
2. **Pacts / lines of convenience** — explicit, time-limited deals with terms and mutual benefit. When the benefit ends, relations revert to affinity.

Examples: Pirates hire out to anyone with coin; Cromdar ↔ Cult (forces ↔ harvest); factions hire Furreedom against the Scientists.

### 8.3 Draft affinity sketch [PROPOSED — to be tuned]
- **Federation**: + Merchants, ± Scientists, + respect for Isolationists; − Cromdar, Pirates, Collectors; distrusts Cult.
- **Merchants**: pragmatic with all; − Pirates; compete with Crabs over water/ice.
- **Cromdar**: − Federation; buys from Merchants; hires Pirates; pact with Cult.
- **Pirates**: neutral to anyone who pays; hunted by Federation.
- **Collectors**: transactional with everyone; opportunistic when others are weak.
- **Cult**: − almost everyone; pact with Cromdar; negotiable when weak.
- **Scientists**: volatile; most are wary-but-interested.
- **Furreedom**: hostile to Scientists only.
- **Transcended / Isolationists**: effectively neutral; defend themselves.

## 9. Boarding [DECIDED unless noted]

- **Top-down tactical**, effectively a shooter; **galaxy time is stopped** but the **local ship sim keeps running** (fires spread, hulls vent, gas leaks). Consequences persist afterwards.
- You control **one Security Officer** — a toned-down Halo Spartan: tough, recharging shield, but scarce ammo/shield cells. Other ships have **combat crews**: mostly groups of weaker units; rare elite champions.
- **Defending:** kill attackers before they kill crew or damage systems. Crew at stations are AI; losing them leaves stations unmanned and the ship degrades. Doors/chokepoints/sealing are tools.
- **Attacking:** you choose what to kill — bridge, engines, reactor, crew (or spare crew for ransom/rep). Wrecking systems reduces loot.
- **Stray fire** can puncture hulls and hit live systems on either ship.
- **Raids on you are tuned as attrition**, not wipeouts — enough to push you into repair/recoup. Enemy party size scales with ship class. [DECIDED]
- Collector boardings capture crew (rescue contracts); Cult boardings kill and repurpose.

### 9b. Boarding spec [DECIDED]
- **Officer kit:** fairly lethal; a primary weapon, a sidearm, and a few consumables (grenades, medkits). Upgrades come from ship tech and faction standing, like everything else.
- **Enemy types:** (1) standard crew: weak, many; (2) faction elites: a few per ship, tougher; (3) specialists (medic, engineer): easier to kill but they matter; (4) faction-specific units: Cromdar heavy troopers, Cult cyborg-augmented units, Crab swarmers.
- **Environment as a weapon:** boarding uses real room state: vent a compartment, cut power to a door, start a fire, shoot a conduit. **Start contained with 3–4 interactions** and add more later (each multiplies content and testing).
- **Your crew:** they **stay at their stations** and do not follow you. You give **time-limited orders** (e.g. "engineering, hold the door", "gunnery, cover bay 2").
- **Defending:** you play the officer. Enemies target systems and crew as they go, so the fight is about attrition and what gets saved. **You can lose** by playing poorly or letting it go wrong; a lost defence is still tuned to cost a system or two, not end the run (§10).
- **Pace:** a typical boarding runs **2–5 minutes**. The galaxy bubble is time-stopped while the local ship sim keeps running (fires and decompression advance).
- **Where it runs** [DECIDED, Stage 4]: the boarding fight is simulated in **Rust at 60 steps per second** (three per 20 Hz tick, on the one clock), deterministic like the rest of the sim. The UI sends the officer's movement, aim and actions each frame and draws interpolated positions; NPC boarders use the same rules. Boarders move at **tile level**; crew at stations stay room-level until they join the fight.
- **Stage 4 covers attacking** (you board the raider) [DECIDED]; defending your own ship arrives with boarding in the galaxy (build-order Stage 15) on the same rules.
- **Boarding rules pinned in Stage 4** [DECIDED with the Stage 4 plan; numbers in `data/ship/boarding.toml`]:
  - **Officer:** health 100 plus a 50-point shield that recharges after 3 s without damage; rifle (30-round magazines, 3 spares) and an unlimited sidearm; 2 incendiary grenades and 1 medkit. A **suit** keeps out bad air and vacuum, but fire still burns.
  - **Shots** are instant rays with a little spread; walls and closed doors stop them; the first body hit takes the damage. A shot passing over a conduit has a 25% chance to cut it (stray fire has consequences).
  - **Doors:** closed doors open for anyone while either side has power; with no power on either side they **lock**. Sealed doors never open. The officer can open and close doors, work the airlock's outer door (venting the airlock) and flip breakers (E).
  - **Enemies** guard their post, engage the officer on sight at their preferred range, and search where they last saw them. The **engineer** runs from the officer and repairs cut conduits and broken systems. Everyone else breathes the ship's air, so venting and fire kill them.
  - **Outcome:** killing the **captain** makes the crew surrender; killing everyone clears the ship; the officer dying loses the raid.

## 10. Death & recovery [DECIDED in outline]

- Officer dies → you **lose that raid** (and its loot), not the game.
- **Replacement body** (clone or robotic) at a **bay** costs a resource and takes time; the fight continues without you meanwhile.
- The bay is a **ship system** — can be destroyed. No bay / no stock → the boarding is lost for real.
- **Crew injury is graded:** a medbay allows *wounded* as well as *dead*. [PROPOSED]
- Losing crew/systems is meant to be devastating enough that raids needn't be hard.
- **Captain capture** [DECIDED]: deliberately **hard** for the Collectors. It requires disabling the ship, winning the boarding defence, taking the bridge and choosing to take the captain alive. Consequence chain: **jailbreak mission** (play the Security Officer, top-down, at a collection site) → **crew rescue on a timer** (your crew or hired NPC crews) → if time runs out, you **hire a new captain and restart in the same galaxy** with a rinky-dink ship; **reputation, alignment and the outfit carry over** (§3). The captured captain (a skilled, experienced character) is lost. Time pressure grows the longer you wait (§7b Collectors).

### 10b. Ship destroyed, insurance & progression [DECIDED]
- **Ship destroyed:** you escape in a pod and wake at the **hub where you insured the ship** (or the nearest friendly hub if uninsured; **if no faction will have you, you fall back to the nearest independent hub**, which never refuses a respawn) with a newly hired captain in the same galaxy. **Reputation and alignment carry over** (they belong to you); ship, cargo and crew are lost. You restart with the starter skiff plus whatever you can afford.
- **Insurance:** optional, **costs money**, priced per faction. **Cheaper with better-aligned factions**; premiums rise with your loss history; payouts cover only a fraction of the ship's value. The insuring hub is your respawn point. It must not be free or universal.
- **Money sinks:** ships and side-grades, hiring and wages, faction-gated tech and standing, ongoing upkeep (fuel, repair parts, insurance).
- **Pacing of the economy:** early game is **scrappy**; midgame forces **choices** about how to spend what you have; late game you can **afford bigger risks**. Tune sinks so earnings never outrun spending too early.
- **No win state.** On retirement or reroll you get a **legacy summary**: wealth, faction shifts you caused, and notable deeds from the chronicle.
- **Soft floor against death spirals:** a broke player can always take a **cheap local hauling contract with no reputation requirement**. It is a way back, not a rescue.

## 11. Ship systems & ship-to-ship combat

**Ship layer** [PROPOSED list]: reactor/power grid, life support (O₂ electrolysis, CO₂ scrubbing, water), hull compartments with bulkheads/doors, thrusters, weapons, shields, medbay, clone/robot bay, cargo (with condition requirements), crew stations, repair/damage control, internal comms.

**Ship-to-ship combat** [DECIDED]:
- Not twitch. **Pirate-ship-style volleys**: weapons charge, volleys land on a cadence, pause available. Battles last minutes, not tens of minutes.
- **Energy allocation** among **guns / thrusters / shields** is the core decision; must be quick to change.
- **Hits land on compartments**, knocking out specific systems.
- **Ship class matters** (arcs, power budget, crew capacity).
- **Positioning is simple:** thrusters set range/angle; angle decides which guns bear.
- **Boarding window:** weakening a ship (shields down, engines crippled) opens a chance to board — a decision between closing in or continuing to shoot.

### Ship structure & presentation [DECIDED unless tagged]
- **Views:** one top-down **deck plan** of the ship serves both command and boarding (same rooms, same layout). Captain's-chair command is **FTL-like** (pause, give crew orders). Ship-to-ship combat is **Starsector-like** (top-down 2D space, real-time with pause, arcs, shields, positioning). Boarding has **Hotline Miami-style presentation** (fast, punchy, readable top-down shooter). [PROPOSED: the ship is controlled by orders, not manual piloting, to keep it non-twitch.]
- **Sim fidelity:** each room is a single volume for gas, water and heat; large rooms are split into zones; fire and venting spread through doors and between zones. Boarding tracks positions at tile level and uses room state as the environment. Tile-level fidelity only for ships in the player's bubble. This is the hardest part to envision, so revisit it early (see §16).
- **MVP ship building:** ship classes have **default layouts across all factions** with **fixed hardpoints** for adding rooms; a few extra weapon hardpoints and swappable weapons. Facilities need **corresponding crew**; hire extras in case one dies; **overflow crew live in crew quarters**. Faction-specific ships and freer ship building come later; set rules make the first spike easier.
- **Power model:** a real grid with breakers, priority-based load shedding, batteries, and conduits that damage can cut. **No manual wiring by the player** (complexity without the fiddly).

### Combat & boarding balance [DECIDED unless tagged]
- **Ship-to-ship:** Starsector *look and tactics* with **naval-style volleys**, controlled by **orders** (move, face, target, energy split) which crew carry out.
- **Heat:** weapons generate heat that the ship must vent through radiators; unmanaged heat causes **onboard fires** that crew must put out. Ties combat into the same ship sim.
- **Boarding lethality:** the Security Officer is **fairly lethal** and enemies are **weak**: a battle of attrition. A bad raid on you typically knocks out a system or two rather than causing total defeat. On the offence, you **win more often than not**, or at least **render their ship useless**. [DECIDED] The best outcome is capturing **cargo, crew and ship intact**; killing everyone is lethal but **unprofitable** (a damaged ship scraps for less, dead crew yield nothing). Tension comes from that collateral constraint, plus time pressure and scarce ammo/shield cells, not enemy lethality.
- **Surrender** [DECIDED]: enemies give up when their **captain is killed**, or when you put their ship into a **failing state** (e.g., about to self-destruct) and they lack the **manpower or the right skills** to fix it. This makes target choice matter (kill the engineers, not just the gunners). [PROPOSED] Thresholds vary by faction (Cromdar fanatics fight to the death; mercenary pirates break sooner), and the crisis you caused becomes a **clock**: you must save the ship and prisoners before it fails.
- **Captured ships are not kept.** Captured crew are **hauled and sold or freed**; the ship is **sold for scrap**. Profitable, not a free upgrade.
- **Prisoners go into cryo pods** [DECIDED] (no food/air/unrest to manage). You can **give them back to their faction** (freeing prisoners of war) or **sell them** to the Cult, Scientists or other nasties **for a moral cost**. Disposition is a **tagged deed** (ruthless/merciful); factions react by their values. [PROPOSED] Pods need a **cryo bay** (a room with capacity) and **power**: a grid failure risks losing the cargo.
- **Scrapping a captured ship** [DECIDED]: attach an **autopilot** and it flies itself to the **nearest trade hub that will accept it**. [PROPOSED] The autopilot is a consumable; the ship travels as a real sim entity along lanes and can be **intercepted**; payout comes on arrival and depends on its condition; hubs differ in what they accept (the **stolen** tag lowers the price or gets it refused).
- **Buying ships** [DECIDED]: bigger classes are bought from shipyards (old ship traded in), with class availability gated by faction standing.

### Ship simulation layers [DECIDED]
- **Layers:** power (reactor, grid with breakers/conduits, batteries, priority shedding); heat (systems produce it, radiators vent it, overheating → shutdowns then fires); life support (per-room O₂, CO₂, pressure, temperature; electrolyzers, scrubbers, tanks, vents); compartments (room graph, doors open/closed/sealed, airlocks, breaches venting to space); damage (hits land on rooms, breaches, electrical shorts, cut conduits); fire (per-room, consumes O₂, spreads through doors, put out by crew, venting or suppression); consumables (fuel, water for O₂, repair parts, ammunition); cargo (mass, holds, environmental conditions, cryo bay); sensors and signatures; crew.
- **Crew needs:** breathable air, safe pressure and temperature, treatment for injury. **No crew food or drink.** Morale is light and driven by conditions (crowded quarters, deaths, pay).
- **Ship-sim rules pinned in Stage 2** [DECIDED with the Stage 2 plan; every number lives in `data/ship/*.toml`]:
  - Each room is one or more **zones** (gas volumes); gas flows through open doors toward equal pressure and mixes; closed doors pass only a little heat. A door to space vents while open.
  - **Vent ducts** link every zone to life support while the vents are powered; a zone's **damper closes below 60 kPa**, so a breach does not drain the ship through the ducts.
  - **Power:** a grid is the rooms joined by intact conduits with closed breakers. Consumers are powered **whole or not at all, in priority order**, so shortage sheds the least important first; batteries cover deficits and charge from surplus.
  - **Unmanned posts** (reactor, electrolyser, helm) run at **half output**.
  - **Fire** burns O₂ into CO₂ and heat, grows with oxygen, dies below 12 kPa O₂, spreads **only through open doors** (a chance per second scaled by intensity) or by autoignition in very hot rooms; crew put it out, or venting starves it.
  - **Crew** walk room to room (tile-level positions come with boarding, Stage 4), pass closed doors but not **sealed** ones, and are harmed by low O₂, high CO₂, vacuum, heat and fire.
  - Not yet simulated: tanks, consumables (water for O₂, fuel, parts), suppression systems, electrical shorts, cargo conditions, sensors. They arrive with the stages that need them.
- **Hit model (MVP):** a shot hits the **outermost room on the side facing the attacker**; heavy weapons **penetrate inward** to rooms behind it, so layout matters. Known side effect: it favours putting the least useful rooms on the outer edge. Possible later: hits landing from above.
- **Smuggling:** **hidden/shielded compartments** hide cargo from scans at the cost of power and cargo space; the ship's heat or power signature can give it away.

### Crew (4c) [DECIDED unless tagged]
- **Roles:** helm, gunnery, engineering (power and heat), damage control and life support, medical, security (defence squads). Every facility needs a corresponding crew member; an **empty post runs at reduced efficiency (~half)** rather than off, except weapons, which need a gunner. Spares live in crew quarters and can fill a post.
- **Internal comms and what crew know** [DECIDED, Draft 57]: a ship has an **internal comms system**. While it works, crew decide from the **exact state of their own ship**. When it is down (damaged, unpowered), each crew member works from **beliefs**: what they have seen themselves, ageing like any other belief (§5d). This keeps crew decisions beliefs-only (§16 item 3); comms makes the belief exact. [PROPOSED] What a crew member sees without comms (own room, through open doors, alarms), how fast beliefs age, and whether comms can fail partly. Same rules for NPC ships.
- **Incidents** [DECIDED, Draft 57]: the ship sim records **cause links**. Each ship holds a table of its own **incidents** (one per root cause, with its child effects and its worst effect); ship events carry their incident's ID. It lives in ship state, not in the galaxy event log, so history compaction (§16 item 6) is unchanged. The UI reads incidents; it never guesses causes (`UI_DESIGN.md`).
- **Crew act unprompted; the captain can still order anyone** [DECIDED, Draft 57]: crew pick up jobs (fires, breaches, repairs, empty posts) by **priority** without being told. The captain can order **individual crew** at any time, as before; **stances and priorities** (`UI_DESIGN.md`, PROPOSED there) set what crew do when not ordered. Spare capacity per department and the time to an incident's next escalation are computed in the sim (escalation as an expected-value forecast that uses no RNG and changes nothing).
- **Skills:** three tiers (**rookie, veteran, elite**) per crew member, improving with use. Same for NPC crews.
- **Wages and morale:** crew cost **wages** (a recurring drain). Unpaid or badly treated crew lose morale and eventually **desert**. **Mutiny is later.** Keep it **not overbearing**; revisit after play.
- **Crew origins (Firefly feel):** you can have crew from factions. They grew up there and hold a **softened version** of that faction's view compared to those still in. **Your crew composition matters before running certain tasks**; the UI should show a pre-job composition check.
- **Origin effects are soft** [DECIDED]: small upsides (contacts, discounts at origin worlds, knowledge of the faction, easier diplomacy) and small friction (morale loss, a chance to leave when you repeatedly act against their origin). The **straw that breaks the camel's back, never the winning play**; refusals only in extreme cases. Tension between crew of rival origins is **skipped for MVP**.
- **Hiring pools** [DECIDED]: faction-specific locations lean heavily on that faction; **no-man's land blends nearby factions**; standing affects who will sign. NPC crews follow the same rules; **faction-locked crews are always of their faction**.
- **Free agents** [DECIDED]: crews like the player's form a loose class, not a faction. They carry a **gossip/news network** and a reputation channel among themselves, but no fleets and no hegemony. [DECIDED]

### Ship classes & progression (4d) [DECIDED unless tagged]
- **Ladder:** **Skiff** (starter; ~6 rooms, 1 small weapon, small hold, 1 extra room slot) → **Courier** (~9 rooms, fast, 2 small weapons, moderate hold) → **Corvette** (~10 rooms, combat-oriented, 3 weapons incl. 1 medium, small hold) → **Hauler** (~14 rooms, big cargo, weak weapons, slow) → **Frigate** (~20 rooms, medium and large weapons, crew 15+). **Capital ships** (battleships, carriers) are NPC-only.
- **Boarding class:** a ship class geared towards boarding exists; NPCs can have them. [PROPOSED] **Assault Cutter**: ~9 rooms, 2 pod bays, reinforced bays, weak guns; relies on disabling a target first.
- **Side-grades:** roles come from room choices rather than separate classes, so you can specialise in combat, hauling or boarding (a smuggler is a Courier with a hidden hold). More classes later; faction-specific ships later.
- **Hardpoints:** weapons come in small / medium / large with an arc (forward, broadside, turret); room slots are typed (cargo, utility, engineering, crew).
- **Boarding method:** **boarding pods** launched from a **pod bay** (a room slot) with **consumable pods**. Gives boarding a cost and a hardware requirement and ties into the boarding window.
- **Upgrades:** rooms and weapons come in **tiers (Mk 1–3)**; faction tech and standing gate the higher tiers (e.g., the Cult's best tech needs high standing).
- **Weapon families (MVP):** kinetic (ammo) and energy (power + heat) first [DECIDED, Stage 3]; missiles (ammo, no heat) and point defence later [PROPOSED].
- **Positioning model** [DECIDED, Stage 3]: combat between two ships is **range plus each ship's facing relative to the other**; thrusters change both. Arcs and the hit model's facing side come from it; 2D positions are derived for display. **Stage 3 is one ship against one;** many-ship fights arrive with abstract fleets (Stage 8) on the same schema.
- **Combat rules pinned in Stage 3** [DECIDED with the Stage 3 plan; numbers in `data/ship/systems.toml` and `[combat]` in `data/ship/sim.toml`]:
  - **Energy split** (guns / thrusters / shields) shares out the ship's whole combat draw; each category is capped by its own systems. Combat systems then compete for power with everything else by priority, so a fight sheds comfort systems first.
  - **Weapons** charge only with a gunner at the post and the power the split gives them; a volley fires when charged, ordered to fire, in arc (±35° of the arc's centre) and in range. Hit chance falls linearly from close range to the weapon's accuracy at maximum range. Kinetic weapons use ammunition and shields absorb half of each hit; energy weapons make heat and shields absorb all of it.
  - **Hits** enter on the side facing the attacker along a random lane, strike the outermost room, and penetrate inward at half damage per room. A hit damages the room's structure and every system in it, opens a breach, may start a fire and injures crew inside. A system at zero health is **broken until crew repair it**.
  - **A ship is beaten** when its hull (room structure) falls to 30% or its crew is gone; a fight with no result in 15 minutes is a draw.
  - **Abstract mode** steps the same state once a second. Every rule is a rate integrated exactly over the step (`1 - exp(-rate·dt)`), so outcomes match full fidelity statistically; parity tests check this over 200 seeds per mode.
  - **Bots** are input sources like the player: they set orders from their own ship and what is visible (range, bearing), and send idle crew to fires and repairs.

## 12. Water as a strategic resource [PROPOSED]

Water is oxygen (electrolysis), crew supply, and a Crab target. Crab expansion and Glacier ice trade tie the galaxy's water to your ship's life support: more Crab-converted worlds, scarcer/pricier "dry" water; Merchants control ice. **Crabs flood worlds and deprive them of their other resources**, so a decent share of space under Crab control is a **supply-chain risk** (the world's previous output is lost until reversed). Whether a Crab-held water world exports water is **left open**, to discuss later. Reversal devices and water-world resource types are contract hooks.

## 13. Tone [DECIDED]

Earnest absurdism. Crabs, fur-loving glacier merchants, and sentient goo are treated with sincerity. Factions never wink. Humour comes from situation and character, not irony.

## 14. Sandbox & history [DECIDED]

- **Sandbox.** The player may declare a galaxy "done" and **reroll** at any time. Later: end objectives purely as flavour; the sim never terminates; the player can tip the balance again.
- **History is a sim output.** Define factions (this doc) → seed a start → run the headless sim for 50–200 simulated years → the generated **chronicle** is the history the player steps into. We tune starting conditions until the history is interesting; authored lore layers on top.
- The galaxy keeps a **chronicle** (wars, coalitions, collapses) the player can read.

### 14b. Galaxy generation [DECIDED]
- **Layout:** ~60 systems in **5–6 regions**. Each major power has a **home region with a clear border**; **independent worlds sit between** as no-man's-land. The **starter region** is a quiet, mixed border zone where a few factions are in contact.
- **World types:** a small set: industrial, agricultural, mining, water, hub/station, wasteland. Type decides what a world produces and needs. **Water worlds are rare** and seeded as Crab targets.
- **Chokepoints:** route topology is generated with **a few deliberate chokepoint systems** (where the sim is most fragile). **Isolationist worlds sit on chokepoints.**
- **History seeding:** starting conditions are hand-written (size, territory, leader); grudges are generated from circumstances plus one or two hand-written scars (§14c); the sim runs headless for 50–200 years to produce the chronicle; we **select starts from runs that meet "interesting" criteria** (no total hegemony yet, at least one live war, a few fallen or remnant factions). **Keep deliberately weird seeds** to avoid biasing toward one galaxy shape. Run many seeds and tweak until the feel is right.
- **Starting strengths:** Federation, Merchants and Cromdar start **roughly balanced** (the triangle); Pirates, Collectors and Cult start **small but active**; Crabs and Scientists start **in the background**.
- **Authored vs generated:** **authored** = factions, leader archetypes, Isolationist reward archetypes. **Generated** = names, world details, minor characters.
- **Generator (Stage 5) [DECIDED]:** tuning and rule targets live in `data/galaxy/` and every galaxy is checked against them (`headless-runner gen-sweep`).
  - **Shape:** a seed carries the system count (**60–120**, default 60) and region count (**5–6**, default 6). Below 60 systems the galaxy is too small for §5e's trip times.
  - **Regions:** region 0 is the **central home**; the others sit on a ring around it. Two ring regions far apart are the **edge homes**; one ring region next to an edge home is the **starter**; the rest are **independent**. Factions are placed into these roles in Stage 8. Homes get more systems than other regions.
  - **Positions** are whole map units, with integer distances (only the ring angles use `libm`), so a galaxy is the same on every platform.
  - **Lanes inside a region:** a relative neighbourhood graph plus short Gabriel-graph edges (sparse, but a region rarely hinges on one system).
  - **No-man's-land:** regions never share a lane. Each outer region borders the centre, and one extra border joins the starter to an edge home. Each border is a **corridor**: a chain of one to three **unclaimed** systems across the gap.
  - **Chokepoints** are measured, not declared: an unclaimed system whose loss makes some trip between bordering regions' capitals **1.5× longer or impossible**. Isolationists will sit on these.
  - **Worlds:** 2–5 per system, typed by region role. Each region's best-connected system has a hub. **Water worlds:** 3–5, each in a different region.
  - **Rules every galaxy passes:**
    - every system is reachable;
    - regions meet only through no-man's-land;
    - the starter borders 2 or more home regions;
    - there are 6–8 chokepoints;
    - there are 3–5 water worlds, in different regions;
    - every lane takes 6–24 h;
    - every world is within 48 h of a world that makes food (§5b-3);
    - the worlds within 24 h of every system make the water they need (§5b-3);
    - the **average trip between region capitals** is 5–10 days. This is §5e's cross-region trip, measured over all region pairs: neighbouring capitals are only about 3–4 days apart, because no lane is longer than 24 h.
  - **Rerolls:** a try that breaks a rule is rerolled from the same seed, up to 100 tries. The default shape averages about 7 tries and about 2 ms per galaxy (throttled).

### 14c. Faction starting conditions [DECIDED]
- **Positions below are typical defaults, not fixed:** the map is random per seed within rules, so "central", "cold edge" and "opposite edge" describe the usual shape, not a requirement.
- **Map shape:** **random per seed within rules** (balanced majors, at least one border in contact), not one fixed map.
- **Grudges:** **generated from circumstances** (shared borders, rival interests), **weighted by morality/alignment** differences, plus one or two hand-written "scars" per run as a spine.
- **Leaders:** authored archetypes; names and tilt values drawn per seed.
- **Federation:** central, best exploration coverage and diplomacy, slow to mobilise, heavy firepower; wary of Cromdar. Leader: cautious diplomat, **a bit on their high horse**.
- **Merchants:** cold edge, densest trade links and hubs; commercial rivalry with the Federation over exploration contracts. Leader: **almost Trumpian**; willing to deceive or sow confusion to get what he wants.
- **Cromdar:** opposite edge to the Merchants, strongest military, strained economy, border dispute with the Federation. **Succession is by battle** (flavour: a new leader is usually fiercer), with leader tilt still clamped mechanically (§7b).
- **Pirates:** two or three innate clans in the gaps between regions, each with a grudge against a different major power; they remember their origins. **Some seeds should let a pirate clan rise to decent power.** Remnant pirates from fallen factions appear later in history.
- **Roster:** **all factions present by default**; as the roster grows we set a **min/max faction count** per run.

#### Smaller factions [DECIDED]
- **Collectors:** one region; small but active single-drive expander; a few **hidden collection sites**; no grudges (work with anyone useful). Leader: patient, obsessive curator.
- **Cyborg Cult:** small home region; **hidden influence already seeded** in a few other factions' worlds (parasitic pacts); starts disliked but tolerated. Leader: smooth, persuasive, hidden agenda.
- **Crabs:** one or two water worlds, expanding outward. A **hive ("brood" state), not a person**, leads them.
- **Scientists:** no territory; a few research stations and ships across regions; **two or three deals open** at the start. Leader: lead researcher with high risk appetite.
- **Furreedom:** a refuge world plus a few enclaves near a Scientist station; unlimited risk tolerance against the Scientists; patron if one exists. Leader: charismatic, short expected lifespan.
- **Transcended:** one or two quiet worlds; opaque capability, never shown; neutral and not interacting. No visible leader.
- **Isolationists:** ~6–8 fortress worlds on chokepoints; generated archetypes with authored rewards; a few start in a "window open" trade state.
- **Relative size:** tiering per §7 (majors large, single-drive expanders small-to-medium, wildcards tiny or untouchable); **tweakable later**.
- **Pre-existing relationships:** **light seeding**: one or two starting pacts and one live war, so early history isn't spent on setup.
- **Water worlds:** generation guarantees **at least three**, **well distributed** so the Crabs have somewhere to go and don't sit in one corner.
- **Hidden starting state:** the Cult's infiltrated worlds and Collectors' sites start hidden from the player and most factions, per the belief rules.

## 15. Open questions

Resolved: ship destruction/capture (§10, §10b), goods (§5b-2), progression (§10b, §11 4d), fleets (§7b), contract generation (§6b), pacing (§5e), information model (§5d), name (internal: **Frontiers**).

Still open:
1. Additional factions beyond the current roster (the roster will grow; a min/max faction count per run is set then).
2. Public title.
3. Whether a Crab-held water world exports water (§12).

## 15b. Later pile

- Faction **splintering** into rebel/splinter factions.
- **Player-posted contracts** and hiring NPC crews for jobs (the player isn't part of a faction yet).
- **Per-faction reputation labels** (flavour overrides over the same tiers).
- **Deliberate misinformation** (false reports, rumours that turn out wrong, faked reports to move markets): "maybe shelf", may be too hard to communicate.
- **Long-range communications** [OPEN, to think about later]: links that keep information fresher over long distances than ships carrying news, and that can be knocked out (for example a line from a war's front to central command). It would change how news travels (§5c). Direction so far: a network belongs to a **faction**, serves that faction and carries news only from places where it has established links, never the whole galaxy; **comms dominance** is a valid faction strategy, which the Merchants might favour. The player (like any crew, pillar 6) can be **given information** from a network, or with high enough standing be **allowed into it**.
- **Zoom layers:** the three map levels are decided (§5f). Still [OPEN]: how the ship's deck plan sits beside the map and trade screens and whether it is the main view (`UI_DESIGN.md`). Decided with the **plan of the game's views** (Stage 13b, first step).

## 16. Technology [DECIDED unless tagged]

**Stack:** **Rust** (cargo workspace) for the deterministic, headless simulation core; **Godot 4.7** (2D, GDScript for thin UI) as the front end; **godot-rust (GDExtension)** as the bridge, confirmed in the Stage 0 spike. Key requirements: headless fast-forward, deterministic seeds, simulation LOD, save/load of full world state, a boarding mode that runs the ship sim at high fidelity inside a frozen galaxy. Build order: `docs/build-order.md`.

### Platform & input [DECIDED]
- **Released on Steam** (PC): **Windows x86-64 and Linux x86-64**. **Keyboard and mouse only.** The Steam Deck and controllers are **not targets** (Draft 57: the game suits mouse control and the Deck constrained the UI). Input still goes through Godot's input-map actions. Steam Cloud saves favour compact save files (ties to history compaction).
- **Renderer: Godot's Forward+.** [DECIDED]

### Hard-to-change decisions [DECIDED unless tagged]

**Hardest (decided before any code is written):**
1. **Determinism and the time model.** Game time is an **integer tick count**. **Strategic tick = 1 game hour** (movement, news, fleets); the **economy steps daily**; the **ship sim runs at a fixed 20 Hz** and only inside the player's bubble or a parity test. [PROPOSED, Draft 57; settled when Stage 13a is planned] **Fidelity follows the ship's state:** the player's ship steps with the abstract stepper (item 2) while nothing is wrong, and switches to full fidelity while it has a live incident, combat or boarding. The trigger is the ship's own state, never whether anyone is watching, and the same rule applies to any NPC ship simulated at ship level; parity tests then cover air and fire as well as combat. Time compression changes how many ticks run per real second, never the step size, so numerics stay stable at any speed. **One clock:** time is a `u64` count of ship-sim steps (1/20 game second; 72,000 per game hour), so the galaxy and the ship sim never convert units; outside a bubble the scheduler jumps a whole hour at a time. The sim step is separate from rendering. **Seeded RNG streams** (one per subsystem/entity, never global); **money and stock are integers**; the ship sim uses `f64` with the pure-Rust `libm` for transcendental functions and no fast-math; ordered or index-based containers only; deterministic parallelism with ordered reductions. A **golden-hash test** compares state hashes on Windows and Linux in CI.
2. **LOD / observer-parity data model.** Abstract fleets and full ships share one state schema so a fleet can materialise mid-battle and write its result back with nothing re-rolled. **[DECIDED: one state, two steppers.]** Every ship always holds the full ship state (rooms, systems, crew, damage); combat rules are one set of functions. Full fidelity steps it at 20 Hz with the real air, fire and crew sim; abstract mode steps the same state in coarse steps with expected-value effects for those inner layers. Materialising converts nothing. The fields are settled by the Stage 3 parity spike.
3. **Beliefs-only AI.** Every faction and crew decision reads from a belief store, never ground truth. **Enforced by crate boundaries** [DECIDED, Draft 52]: decision code lives in a `sim-ai` crate that depends only on `sim-beliefs` (observation and belief types, the public rules such as the price formula, known geography, seeded RNG streams) and `sim-data`, never on `sim-core`. `sim-core` builds each decision-maker's view from what it has observed, calls the AI as pure functions, and applies the chosen actions. The compiler therefore guarantees AI code cannot name a world, market or fleet. The NPC trader planner moves into `sim-ai` as well.
4. **The player is just a crew with an input source.** No player special cases in sim logic; a scripted player bot uses the same input source.
5. **The sim/UI boundary.** The sim runs **in-process via GDExtension on its own thread**. The UI sends **commands** into a queue and receives **immutable snapshots and an event stream**. No game rules in GDScript.
6. **Event log and history compaction.** An **append-only truth log** of typed events with stable IDs, kept separate from belief state. Compaction by age: **full detail for about the last game year, per-decade summaries after that, headline chronicle entries kept forever**. [Thresholds tunable.] **As built (Stage 8a, Draft 53):** `data/history/history.toml` sets the full-detail window (365 days); every 30 days older events fold into per-kind counts per decade. Headlines so far are the galaxy's creation and **famines**: a world whose people have been dying of hunger or thirst for `famine_after_days` (14) in a row, ended after as many days without deaths. A famine within `famine_repeat_years` (5) of the same world's last one is recurring: counted, not a headline. A 30-year save is about 0.6 MB with about 2,000 events in full detail.
7. **Ship layout data format.** **Tiled JSON** maps with layers for the tile grid, rooms and zones, doors, hardpoints and conduits, validated by the lint command. Schema: `docs/ship-layout-format.md`.
8. **NPC individuality granularity.** Opinions of you held at crew/ship level plus named key characters, not every crew member. **[DECIDED: crew-level opinions plus named key characters.]**

**Moderate:**
- **Deed-tag vocabulary** (the backbone of alignment, values and morale): extensible, but changing existing tags ripples through faction weights.
- **Scale numbers** (~60/200/400): benchmarked in the galaxy-scale stage; data-driven design keeps them adjustable.
- **Seeds:** a seed is **one shareable string** encoding game version, content-data hash and generation config. **The same seed and version give the same galaxy on every supported platform** (Windows and Linux are both x86-64 and the determinism rules above cover the OS difference). A seed from a different version or content hash is **refused with a clear message**; galaxies are not reproducible across versions. Save files can be shared as-is. Format: `F1-<version>-<content hash, 8 hex>-<config in Crockford base32, 5 groups of 4>-<2 check characters>`; case and spaces are ignored and the check characters catch typos. The format tag is bumped when the config fields change.
- **Save-format versioning:** every save carries a format version and content hash. A save from a newer version is refused; saves from older *released* versions are migrated. No compatibility promise before the first public release: until then any other game version or save format is refused. Layout: magic bytes, save-format version, game version, content hash, then the full sim state (serde + postcard). Goods, factions and ship classes are data-driven from day one.
- **Generation-time budget** [PROPOSED; measured in the galaxy-scale stage]: a new galaxy with 100 years of pre-history in **≤60 s on the reference CPU** (stretch 30 s); a 100-seed × 100-year sweep in **≤12 min on the dev PC** (raised from 10 in Stage 6b, Draft 54).

**Easy to change:** numbers and balance, faction names, tone and flavour, the goods list contents, UI layouts, contract templates.

### Early risk spikes [DECIDED; scheduled in `docs/build-order.md`]
Validated on their own before the full build:
1. **Ship sim fidelity:** rooms/zones, gas, fluid, heat and fire at ship scale, with crew interaction.
2. **LOD parity:** abstract vs full-fidelity engagements (the no-observer-effect rule).
3. **Boarding feel:** Hotline-style top-down combat with a shielded officer.
4. **Headless galaxy at target scale** (≈60 systems, ≈200 worlds, ≈400 ships) with test levers and a scripted player bot.

## 17. Changelog

- Draft 77 — Fleets forget havens they find empty (§7b Hunting); found when seed 50 failed the Stage 9 part 4 gate.
- Draft 76 — Crews' records and opinions as built (§5c "As built (Stage 9 part 4)"): opinions move 3 times a tag's size and drift a point every 30 days (at standing rates they vanished within a week); kept by trader slot; heard board summaries kept beside the crew's own sightings; measured spread, gossip, save size and cost.
- Draft 75 — Crews' records and opinions of ships met for Stage 9 part 4 (§5c): light records with names, counters and fates; the last 500 dead records kept plus notable ones; opinions (at most 16 per crew) formed only by witnessing deeds at a shared planet or by being rescued, weighed by the crew's alignment, drifting with the ratchet; gossip of pirate reports and board summaries between crews that like each other.
- Draft 74 — Contracts as built (§6b "As built (Stage 9 part 3)"): rewards set aside at posting and paid from a faction contract fund filled by 5 % of its levy (paying from everything above the reserve emptied treasuries); local deliveries from every world, big deliveries, scouting and smuggling from hubs chosen from beliefs, rescue posted by the nearest faction that heard of the wreck and values rescue; deliveries paid on delivery, other kinds on return to the posting world; caught smugglers fail without a broken-contract deed; sightings carry a board summary; the player can take and abandon contracts.
- Draft 73 — Contracts for Stage 9 part 3 (§6b): boards per world, hubs posting the big ones; factions pay from treasuries and independent worlds from a purse of market sales; delivery from shortfalls, scouting done through the news, rescue of stranded wrecks after failed escapes, smuggling of goods banned by a world's holder that costs it influence; failure as `break_contract` and lost bonds; no contracts at Marked; NPC crews take contracts from this part; hired freighters left alone.
- Draft 72 — Reputation (§5c), decided and built as Stage 9 part 2: the deed-tag list is decided, with which part of the build earns each; trading moves standing only a little; three snowball brakes (per-tag ceilings, shrinking gains, affinity spillover); independent worlds have values of their own. As built: standing per crew with every faction and world, deeds heard through the news of each world, ratchet drift, prices by tier, refused docking at Anathema or a faction's blacklist, blacklists lifted by new leaders.
- Draft 71 — Physical pirates as built (§7b, Stage 9 part 1): packs on lanes, catch chance, escape and losses, crews replaced at hubs, news only of attacks, clans growing only as far as their prey carries them. Until the player screens, the player's escape follows the crews' rule.
- Draft 70 — Physical pirates (§7b): packs on lanes, escape while attacked, ships lost and replaced, clans that learn rich lanes. Supersedes the toll decisions on the unmerged `design/map-and-planets` branch.
- Draft 69 — Stage 9 choices: about 12 deed tags as data, every deed needs a carrier, factions and worlds remember (crews only ships they met), what low tiers do before combat (§5c); first contract types and what makes them worth taking (§6b). All 400 traders become crews that can be killed (build-order Stage 9).
- Draft 68 — Water rule in generation (§5b-3). Fates (§7b): falls should come mostly from the player tipping the scales; measured with player bots from Stage 9, and only nudged if bots do not cause more.
- Draft 67 — Fates (§7b Fates) and the Merchants' war supply and growth compulsion (§7b Merchants) as built.
- Draft 66 — Pirate clans and tolls as built (§7b Pirates): encounters by temperament, tolls and refusals, real ships in duels, clans absorbing each other, factions hunting and sacking havens.
- Draft 65 — Planets as places as built (§5f): ports, real flights for every trader, trade only at your planet, system-wide live prices; same-system runs (§5b-3) are flights now.
- Draft 64 — Administration costs (§7b factions core): realms above 50 million people spend a growing share of their surplus on running themselves, so the richest faction no longer banks 105M in a century.
- Draft 63 — Favours (§8.1): a faction in strife buys back part of what strife takes from its far worlds, at a price doubling each year of strife. Hoards outside strife measured, not yet fixed.
- Draft 62 — Pirate tolls (§7b): a demand pauses; refusing means ship combat; paying earns no standing, refusing loses it, and bad enough standing means attack without a demand; tolls are usually cheap; repeated refusals build a per-clan grudge that fades slowly; a refusal is far likelier to end in a raid than an ambush is; in Stage 8e a refusal uses the raid roll and standing is a per-clan refusal count. A crew can be given network information or, with high standing, join the network. Long-range communications direction noted, still [OPEN] (§15b).
- Draft 61 — Planets and the map (§5f): the ship is at a planet; 1 game hour between planets of a system; trade and contract acceptance only at that planet; jumps can target a planet; every planet has a market and local contracts, hubs hold shipyards, major repairs and big contracts; three scroll-wheel map levels (territory, local group, system), replacing most of the zoom-layers open item (§15b). Live information covers the whole system you are in; warship yards unchanged. Long-range communications added to the later pile as [OPEN] (§15b). Not built yet (Stage 8f).
- Draft 60 — Hunger over 100 years (§5b-3): a world grows only while food and water are at the full wanted stock (`grow_with_cover_pct` 50 to 100). Seed 93's world 187 starved because big worlds kept growing on half-empty larders.
- Draft 59 — Stage 8d as built (§7b "As built: hegemony, coalitions, Federation and Cromdar"): hegemony score and hegemon, coalitions, generic faction traits (restraint and deterrence, war need, manpower, succession by challenge), occupation costs for every conqueror, and the dev hegemon lever with a full navy. Criterion 4's band agreed: 0.5–6 churn events a decade in at least 80% of seeds (§4).
- Draft 58 — Internal strife acts on territory (§8.1): from the day a faction becomes the hegemon, its worlds outside its home region and hub system lose influence weekly, more for a higher score and for each year of strife, and strife lasts until its score falls well below the hegemony's end line. Worlds strife breaks away secede and are closed to that faction for about ten years. It replaces strife as extra upkeep, which never bit because a hegemon's levy far exceeded its upkeep.
- Draft 57 — Steam Deck and controllers dropped as targets: Windows and Linux, keyboard and mouse only (§16). Ship crew (§11): internal comms decides whether crew know their ship exactly or work from beliefs; ship incidents with cause links held in ship state, outside the galaxy event log; crew act unprompted by priority while individual orders stay. Proposed: ship fidelity follows the ship's state (§16 item 1). Zoom layers are decided with a plan of the game's views (§15b). UI principles live in `UI_DESIGN.md`.

- Draft 56 — Stage 8c as built (§7b "As built: fleets, war and pirates"): warship classes as full ships, shipyards buying from the market with outstanding needs on order (war demand in prices), supply and blockades, war and peace on goals from beliefs, defence of invaded systems, battles of paired duels, occupation, basic pirate cells with havens, raids, fencing and upkeep, and raided traders avoiding the system. The 8b every-faction-survives criterion becomes a cap across seeds (15%). Sightings carry fleet strength (§5c).

- Draft 55 — Stage 8b as built (§7b "As built: factions core"): influence with control and keep thresholds, welfare-scaled levies against distance-based upkeep with unrest, weekly decisions from beliefs, leaders with strength and succession, two-sided pacts with belief sharing and growing grudges, faction headlines and sweep criteria. Sightings now carry influence and welfare (§5c).
- Draft 54 — Stage 6b: traders trade between worlds in the same system (§5b-3); a gap may not take a region's own food or water (§5b-2); hunger limits become sweep criteria (§5b-3); the sweep budget rises to 12 min (§16). Generation: food and medicine are never a region's starting gap, and a new food rule puts every world within 48 h of a farm (§5b-2, §5b-3, §14b). The hunger diagnosis showed chronic hunger came from worlds far from food, not from traders not knowing about them.
- Draft 53 — Stage 8a as built: news carried by ships to faction hubs (§5c), the chronicle and compaction with famines as headlines (§16 item 6), population growth needs a stock buffer (§5b-3). Chronic hunger traced to the trader planner; Stage 6b added to the build order.
- Draft 52 — Beliefs-only AI enforced by crate boundaries (`sim-beliefs`, `sim-ai`; §16 item 3). Many-ship battles as pairings of Stage 3 duels (§7b). Stage 8 split into 8a–8d (`docs/build-order.md`).
- Draft 51 — Strategic hour in three phases with parallel trader planning (§5b-3); identical results serial or parallel.
- Draft 50 — Stage 7 player trading pinned (§5b-4): the player is a command-piloted trader on NPC rules, mixed holds for all traders, immediate orders on the hourly clock, charts (NPCs know the galaxy, the player the starter region), recent trades per system.
- Draft 49 — Goods capped at 32 by lint (§5b-3); economy cost updated after the planner speed-up, which brings the sim inside the reference-CPU margin without parallel planning.
- Draft 48 — Stage 6 economy pinned (§5b-3): integer markets with a need ceiling, worlds sell only surplus, production and population rules, about 400 traders (half bulk freighters) planning from their own sightings with arrival estimates and fetch runs, starting gaps and the supply rule, sweep criteria.
- Draft 47 — Stage 5 galaxy generator pinned (§14b): seed shape (60–120 systems, 5–6 regions), region roles, corridors through no-man's-land, measured chokepoints, world and water placement, the rule checks and rerolls.
- Draft 46 — Stage 4 boarding rules pinned (§9b): officer kit and suit, hitscan shots that can cut conduits, doors locking without power, enemy behaviour and the engineer, surrender on the captain's death.
- Draft 45 — Boarding runs in Rust at 60 Hz with per-frame inputs; Stage 4 covers attacking only (§9b).
- Draft 44 — Stage 3 combat rules pinned (§11): energy split, weapon charging and arcs, shields by weapon family, the hit model with penetration, broken systems and repair, defeat at 30% hull, abstract stepping with rate-exact rules, bots as input sources.
- Draft 43 — LOD schema decided: one state, two steppers (§16 item 2). Combat positioning is range plus facing; Stage 3 is 1v1; kinetic and energy weapons first (§11).
- Draft 42 — Stage 2 ship-sim rules pinned (§11): zones, vent ducts with dampers, whole-or-nothing priority shedding, unmanned posts at half output, fire spread through open doors, crew blocked only by sealed doors. Ship layout schema in `docs/ship-layout-format.md`.
- Draft 41 — Zoom layers (territory → local group → system → planet → ship, scroll wheel) added to the later pile as [OPEN] (§15b).
- Draft 40 — Stage 1 details recorded (§16): one clock in 1/20 s ticks, seed string format, save layout and pre-release refusal of other versions.
- Draft 39 — Renderer decided: Forward+, with the Steam Deck reached by switching effects off (§16).
- Draft 38 — Technology decided (§16): Rust sim, Godot 4.7 front end, in-process godot-rust bridge; time model (integer ticks, hourly strategic, daily economy, 20 Hz ship sim); beliefs-only AI enforced by visibility; append-only event log with age compaction; Tiled JSON ship layouts. Seeds are shareable within a version across Windows and Linux/Steam Deck (replaces "shareable galaxies are not a feature"). Save-format policy and provisional generation-time budget added. Build order moved to `docs/build-order.md`.
- Draft 37 — Decisions from the consistency pass: outfit/account-level reputation (financier model), Cromdar succession as flavour, clients don't lie (illegal hauls visible), independent respawn fallback, Crab conversion deprives worlds (water export left open).
- Draft 36 — Consistency pass: stale tags and open items cleaned; grudge wording, positions and §15 reconciled. Five questions raised (captain-capture reputation, Cromdar leader ratchet, lying contract clients, respawn fallback, Crab water exports).
- Draft 35 — Internal project name: Frontiers.
- Draft 34 — Goods production, scarcity, chains, perishables (§5b-2).
- Draft 33 — Smaller faction starting conditions (§14c).
- Draft 32 — Faction starting conditions for Federation, Merchants, Cromdar, Pirates (§14c).
- Draft 31 — Contract generation (§6b).
- Draft 30 — Headless success criteria locked (§4).
- Draft 29 — Step 9: boarding spec (§9b).
- Draft 28 — Step 8: galaxy generation (§14b).
- Draft 27 — Step 7: ship destruction, insurance, money sinks, economy pacing, no win state + legacy summary, soft floor (§10b).
- Draft 26 — Platform & input decided; NPC granularity decided; shareable galaxies dropped.
- Draft 25 — Time & pacing (§5e); hard-to-change decisions list (§16).
- Draft 24 — Player information model (§5d); misinformation to the later pile.
- Draft 23 — Ship classes & progression (4d); free-agent news network confirmed.
- Draft 22 — Crew origin effects soft, hiring pools, free agents as a loose class.
- Draft 21 — Crew (4c): roles and posts, skill tiers, wages/morale/desertion, crew origins.
- Draft 20 — Ship simulation layers (4b): list, crew needs (no food/drink), hit model, smuggling.
- Draft 19 — Surrender conditions (captain death or unrecoverable ship failure).
- Draft 18 — Prisoners (cryo pods), scrapping by autopilot, buying ships, best-outcome rule locked.
- Draft 17 — Combat & boarding balance (heat → fires, boarding lethality, captured ships/crew rules).
- Draft 16 — Ship structure & presentation (views, fidelity, MVP ship building, power model); early risk spikes.
- Draft 15 — Furreedom coalition rule decided; hegemony/coalition structure and independent-world agency added as proposals (§8.1).
- Draft 14 — Isolationist worlds mechanics (§7b). All faction special mechanics now drafted.
- Draft 13 — Transcended mechanics (§7b).
- Draft 12 — Furreedom mechanics (§7b).
- Draft 11 — Scientists' Coalition mechanics; Crab dampers confirmed (§7b).
- Draft 10 — Crabs mechanics; captain-capture chain decided (§7b, §10).
- Draft 9 — Collectors mechanics (§7b).
- Draft 8 — Cyborg Cult mechanics; Merchants-and-war momentum effect refined (§7b).
- Draft 7 — Cromdar mechanics (§7b).
- Draft 6 — added Information & beliefs, Federation and Merchants mechanics (§7b).
- Draft 5 — Pirates mechanics locked (§7b), Pirates faction entry updated.
- Draft 4 — added §7b Faction simulation framework (fleets, observer rule, influence, war, fates, piracy-as-idea, leaders), pillar 8, later pile.
- Draft 3 — added §5c Reputation, alignment & news; economy goods/currencies confirmed (Glacier Marks kept).
- Draft 2 — added pillars 6–7 (same rules for everyone; sim first, player later), §5b Economy (rules decided; goods/currencies proposed).
- Draft 1 — consolidated from ideation discussion (concept, factions, ship/boarding/combat, balance model, size recommendation).
