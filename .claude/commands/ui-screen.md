---
description: Design a Frontiers screen or UI feature before building it
argument-hint: [screen or feature]
---
Design this UI: $ARGUMENTS

Read CLAUDE.md, DESIGN.md and UI_DESIGN.md first. Stop for my approval at the end of each stage. Do not write game code before stage 3.

1. **Decisions.** List what the captain decides here, how urgent each is, the facts needed, and what the crew do unprompted. Ask me about gaps. Push back on weak or conflicting requirements. STOP.
2. **Wireframes.** Make 2-3 structurally different grey-box mockups at 1920x1080, each shown under the relevant test scenarios. For each, give clicks per task and what it sacrifices. STOP.
3. **Fixtures.** Define repeatable sim states for the scenarios. Agree any sim data the UI needs, including cause links. STOP.
4. **Build.** Implement the chosen wireframe in Godot using one shared Theme and reusable components.
5. **Audio.** Follow the CLAUDE.md audio pass for each new alert or player action. Add a cue mapped from a sim event, add a placeholder recipe in `tools/gen_sounds.ps1` and regenerate. Add a test that the cue fires and list the cue in `docs/audio-bible.md`.
6. **Verify.** Run each fixture and save a PNG of the rendered viewport. If you cannot render, say so; do not judge the UI from code.
7. **Critique.** Give a fresh subagent only the PNGs and UI_DESIGN.md. Ask it what is most urgent, what crew are doing and what can be ordered, then compare with the fixture. Fix failures, at most 3 rounds.
8. **Playtest.** Give me the steps to run each scenario. I decide whether it passes.
